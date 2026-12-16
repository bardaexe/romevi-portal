// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The player's own view (`/account/profile-shares`): each server with its fields' decisions.

use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Set, Shares};
use super::{FIELDS, store};
use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

async fn shares(state: &AppState, user: Uuid, server: Option<Uuid>) -> ApiResult<Vec<Shares>> {
    let rows = store::shares(&state.db, user, server).await?;
    let mut list: Vec<Shares> = Vec::new();
    for (server_id, name, field, decision, at) in rows {
        match list.last_mut() {
            Some(last) if last.server_id == server_id => {
                last.fields.insert(field, decision);
                last.updated_at = last.updated_at.max(at);
            }
            _ => list.push(Shares {
                server_id,
                name,
                fields: BTreeMap::from([(field, decision)]),
                updated_at: at,
            }),
        }
    }
    Ok(list)
}

/// The servers the player decided something for, with each field's decision.
pub async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Shares>>> {
    Ok(Json(shares(&state, user.id, None).await?))
}

/// One field on or off for a server the player already decided something for.
pub async fn set(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(server): Path<Uuid>,
    Json(body): Json<Set>,
) -> ApiResult<Json<Shares>> {
    if !FIELDS.contains(&body.field.as_str()) {
        return Err(ApiError::bad(
            "invalid_field",
            "the fields are avatar, username, nickname, email and about",
        ));
    }
    if !matches!(body.decision.as_str(), "shared" | "refused") {
        return Err(ApiError::bad(
            "invalid_decision",
            "a field is shared or refused",
        ));
    }
    if !store::any_decision(&state.db, user.id, server).await? {
        return Err(ApiError::NotFound);
    }
    store::set(&state.db, user.id, server, &body.field, &body.decision).await?;
    shares(&state, user.id, Some(server))
        .await?
        .pop()
        .map(Json)
        .ok_or(ApiError::NotFound)
}

/// Undoes "Don't ask again": the server may ask about those fields again (they are undecided).
pub async fn ask_again(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(server): Path<Uuid>,
) -> ApiResult<StatusCode> {
    store::forget_never(&state.db, user.id, server).await?;
    Ok(StatusCode::NO_CONTENT)
}
