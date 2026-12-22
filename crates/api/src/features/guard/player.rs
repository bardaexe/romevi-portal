// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's guard session, and a player's own standing and appeals.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

use super::client::configured;
use super::join::refusal;
use crate::identity::{Auth, LauncherAuth, audit};
use crate::platform::error::ApiResult;
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::state::AppState;

/// Opens a guard session. The body is the guard's and is passed on unread; a banned player gets
/// no session.
pub async fn open_session(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    check(&state.limits.guard, &user.id)?;
    let body = json!({ "account": user.id, "address": ip.0, "body": STANDARD.encode(&body) });
    let answer = configured(&state)?.post("/sessions", &body).await?;
    refusal(&state, &answer).map_or(Ok(Json(answer)), Err)
}

/// A guard's report, passed on unread.
pub async fn report(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    body: Bytes,
) -> ApiResult<Json<Value>> {
    check(&state.limits.guard, &user.id)?;
    let body = json!({ "account": user.id, "body": STANDARD.encode(&body) });
    let answer = configured(&state)?.post("/sessions/reports", &body).await?;
    Ok(Json(answer))
}

/// The player's bans in force and their appeals.
pub async fn standing(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Value>> {
    let path = format!("/accounts/{}/standing", user.id);
    Ok(Json(configured(&state)?.get(&path).await?))
}

#[derive(Deserialize)]
pub struct NewAppeal {
    /// The case number in the ban notice.
    ban: i64,
    body: String,
    /// A second appeal has to bring something new.
    #[serde(default)]
    new_facts: bool,
}

pub async fn file_appeal(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(appeal): Json<NewAppeal>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    check(&state.limits.support, &user.id)?;
    let body = json!({ "ban": appeal.ban, "body": appeal.body, "new_facts": appeal.new_facts });
    let path = format!("/accounts/{}/appeals", user.id);
    let filed = configured(&state)?.post(&path, &body).await?;
    let detail = json!({ "ban": appeal.ban });
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "guard.appeal_filed",
        detail,
    )
    .await;
    Ok((StatusCode::CREATED, Json(filed)))
}

pub async fn appeal(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    let path = format!("/accounts/{}/appeals/{id}", user.id);
    Ok(Json(configured(&state)?.get(&path).await?))
}
