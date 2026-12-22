// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A release run tells the service something in a note it signed. The portal carries it unread; the
//! service checks the signature, so the release token alone tells it nothing.

use axum::Json;
use axum::extract::State;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::client::configured;
use crate::identity::{ReleaseTool, audit};
use crate::platform::error::ApiResult;
use crate::platform::http::ClientIp;
use crate::state::AppState;

#[derive(Deserialize, Serialize)]
pub struct Note {
    note: String,
}

pub async fn note(
    State(state): State<AppState>,
    ip: ClientIp,
    _: ReleaseTool,
    Json(note): Json<Note>,
) -> ApiResult<Json<Value>> {
    let guard = configured(&state)?;
    let answer = guard.post("/release-notes", &json!(note)).await?;
    audit(&state, None, Some(ip), "guard.release_note", json!({})).await;
    Ok(Json(answer))
}
