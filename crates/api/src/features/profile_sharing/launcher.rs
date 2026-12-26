// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The player's launcher shows a request (`/launcher/profile-requests/{id}`) and sends the
//! player's answer.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Answer, LauncherShares, Prompt, PromptServer, Set};
use super::{FIELDS, account, store};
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
            "the fields are email and about",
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

/// Which servers get the player's email address and about text.
pub async fn shares(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
) -> ApiResult<Json<LauncherShares>> {
    check(&state.limits.profile_answers, &user.id)?;
    Ok(Json(LauncherShares {
        email_verified: user.trusted(),
        servers: account::shares(&state, user.id, None).await?,
    }))
}

/// The player's answer about one field for a server, before they join it or later in the launcher.
pub async fn share(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(server): Path<Uuid>,
    Json(body): Json<Set>,
) -> ApiResult<StatusCode> {
    check(&state.limits.profile_answers, &user.id)?;
    if !FIELDS.contains(&body.field.as_str()) {
        return Err(ApiError::bad(
            "invalid_field",
            "the fields are email and about",
        ));
    }
    let shared = match body.decision.as_str() {
        "shared" => true,
        "refused" => false,
        _ => {
            return Err(ApiError::bad(
                "invalid_decision",
                "a field is shared or refused",
            ));
        }
    };
    if shared && body.field == "email" && !user.trusted() {
        return Err(ApiError::bad(
            "email_not_confirmed",
            "confirm your email address first",
        ));
    }
    if !store::server_exists(&state.db, server).await? {
        return Err(ApiError::NotFound);
    }
    store::set(&state.db, user.id, server, &body.field, &body.decision).await?;
    Ok(StatusCode::NO_CONTENT)
}
