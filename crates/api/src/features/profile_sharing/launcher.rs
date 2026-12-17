// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's launcher shows a request (`/launcher/profile-requests/{id}`) and sends the
//! player's answer.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Answer, Prompt, PromptServer};
use super::{FIELDS, store};
use crate::identity::{LauncherAuth, User};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

fn settled() -> ApiError {
    ApiError::conflict(
        "settled",
        "this request was already answered, or it expired",
    )
}

/// A pending request of the signed-in player's, for the launcher to show.
pub async fn prompt(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Prompt>> {
    check(&state.limits.profile_answers, &user.id)?;
    let row = store::prompt(&state.db, id, user.id)
        .await?
        .ok_or(ApiError::NotFound)?;
    if !row.pending {
        return Err(settled());
    }
    let fields = FIELDS
        .into_iter()
        .filter(|field| row.ask.iter().any(|asked_field| asked_field == field))
        .map(str::to_owned)
        .collect();
    Ok(Json(Prompt {
        id,
        server: PromptServer {
            id: row.server_id,
            name: row.name,
        },
        fields,
        email_verified: user.trusted(),
        expires_in: row.expires_in,
    }))
}

/// Each field's decision from the answer: the fields asked, and with "Don't ask again" every
/// other field as `never`.
fn decisions(user: &User, body: &Answer, ask: &[String]) -> Vec<(&'static str, &'static str)> {
    let mut decided = Vec::new();
    for field in FIELDS {
        let asked = ask.iter().any(|asked_field| asked_field == field);
        let shares =
            body.share.iter().any(|shared| shared == field) && (field != "email" || user.trusted());
        if asked {
            let decision = match (shares, body.never_ask) {
                (true, _) => "shared",
                (false, true) => "never",
                (false, false) => "refused",
            };
            decided.push((field, decision));
        } else if body.never_ask {
            decided.push((field, "never"));
        }
    }
    decided
}

/// The player's answer to a pending request.
pub async fn answer(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(id): Path<Uuid>,
    Json(body): Json<Answer>,
) -> ApiResult<StatusCode> {
    check(&state.limits.profile_answers, &user.id)?;
    if body.share.len() > super::MAX_ASKED
        || body
            .share
            .iter()
            .any(|field| !FIELDS.contains(&field.as_str()))
    {
        return Err(ApiError::bad(
            "invalid_field",
            "the fields are avatar, username, nickname, email and about",
        ));
    }
    let mut tx = state.db.begin().await?;
    let Some((server, ask)) = store::settle(&mut tx, id, user.id).await? else {
        let known = store::request_exists(&mut tx, id, user.id).await?;
        return Err(if known { settled() } else { ApiError::NotFound });
    };
    if !body.dismiss {
        // "Don't ask again" leaves what the player shares with the server as it is.
        let decided: Vec<(&str, &str, bool)> = decisions(&user, &body, &ask)
            .into_iter()
            .map(|(field, decision)| {
                let keep_shared =
                    decision == "never" && !ask.iter().any(|asked_field| asked_field == field);
                (field, decision, keep_shared)
            })
            .collect();
        store::decide(&mut tx, user.id, server, &decided).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
