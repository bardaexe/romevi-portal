// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game server asks with its license key. The portal names the server and its owner; a
//! server learns no identifier and no other server's bans.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use super::client::configured;
use crate::identity::{License, audit};
use crate::platform::error::ApiResult;
use crate::state::AppState;

/// The guard sessions of this server's players: which went quiet, and each PC's name here.
pub async fn sessions(State(state): State<AppState>, license: License) -> ApiResult<Json<Value>> {
    let path = format!("/servers/{}/sessions", license.server_id);
    Ok(Json(configured(&state)?.get(&path).await?))
}

#[derive(Deserialize)]
pub struct Flags {
    /// Passed on unread.
    flags: Vec<Value>,
}

pub async fn flags(
    State(state): State<AppState>,
    license: License,
    Json(report): Json<Flags>,
) -> ApiResult<StatusCode> {
    let path = format!("/servers/{}/flags", license.server_id);
    let body = json!({ "flags": report.flags });
    configured(&state)?.post(&path, &body).await?;
    Ok(StatusCode::ACCEPTED)
}

pub async fn bans(State(state): State<AppState>, license: License) -> ApiResult<Json<Value>> {
    let path = format!(
        "/servers/{}/bans?owner={}",
        license.server_id, license.owner_id
    );
    Ok(Json(configured(&state)?.get(&path).await?))
}

/// A server's ban: an account, the PC it plays on (`hardware`), or a PC by its name here (`alias`).
#[derive(Deserialize, Serialize)]
pub struct NewBan {
    #[serde(default)]
    account: Option<Uuid>,
    #[serde(default)]
    alias: Option<String>,
    #[serde(default)]
    hardware: bool,
    /// Every server of this owner.
    #[serde(default)]
    all_servers: bool,
    /// `owner`, `admin`, `resource` or `anticheat`.
    source: String,
    /// What the player reads.
    #[serde(default)]
    reason: String,
    /// Until when (RFC 3339); left out: for good.
    #[serde(default)]
    until: Option<String>,
}

pub async fn ban(
    State(state): State<AppState>,
    license: License,
    Json(ban): Json<NewBan>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let mut body = json!(ban);
    body["owner"] = json!(license.owner_id);
    let path = format!("/servers/{}/bans", license.server_id);
    let placed = configured(&state)?.post(&path, &body).await?;
    let detail = json!({ "server_id": license.server_id, "number": placed["number"] });
    audit(&state, None, None, "guard.server_ban", detail).await;
    Ok((StatusCode::CREATED, Json(placed)))
}

pub async fn unban(
    State(state): State<AppState>,
    license: License,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let path = format!(
        "/servers/{}/bans/{id}?owner={}",
        license.server_id, license.owner_id
    );
    configured(&state)?
        .send(Method::DELETE, &path, Vec::new(), None)
        .await?;
    let detail = json!({ "server_id": license.server_id, "ban": id });
    audit(&state, None, None, "guard.server_unban", detail).await;
    Ok(StatusCode::NO_CONTENT)
}
