// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The launcher's handlers.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::json;
use time::OffsetDateTime;

use super::model::{JoinRequest, JoinTicket, LauncherUser, ProblemReport, ReportSent};
use super::store;
use crate::identity::{LauncherAuth, User};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::signing::{TICKET_SECONDS, ticket_id};
use crate::state::AppState;

/// Hex digits in a server's sign-in key (32 bytes).
const KEY_HEX_DIGITS: usize = 64;

pub async fn me(LauncherAuth(user): LauncherAuth) -> Json<LauncherUser> {
    Json(LauncherUser::from(&user))
}

/// The server's 64-hex sign-in key, lower-cased.
fn audience(given: &str) -> ApiResult<String> {
    let audience = given.trim().to_ascii_lowercase();
    if audience.len() != KEY_HEX_DIGITS || !audience.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(ApiError::bad(
            "audience",
            "audience must be the server's 64-character sign-in key",
        ));
    }
    Ok(audience)
}

/// What a join ticket says: who the player is, for which server (and its key, when known).
fn ticket_claims(
    state: &AppState,
    user: &User,
    audience: &str,
    key: Option<&str>,
) -> serde_json::Value {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let mut claims = json!({
        "iss": state.config.link(""),
        "aud": audience,
        "sub": user.id,
        "name": user.username,
        "nickname": user.nickname,
        "roles": user.roles,
        "trusted": user.trusted(),
        "iat": now,
        "exp": now + TICKET_SECONDS,
        "jti": ticket_id(),
    });
    // The server refuses a ticket whose `key` is not its own.
    if let Some(key) = key {
        claims["key"] = json!(key);
    }
    claims
}

/// A join ticket for the game server with sign-in key `audience`.
pub async fn join(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<JoinRequest>,
) -> ApiResult<Json<JoinTicket>> {
    check(&state.limits.oauth, &ip.0)?;
    let audience = audience(&body.audience)?;
    let mut key = None;
    if let Some(server) = body.server {
        crate::features::profile_sharing::joined(&state, user.id, server).await?;
        key = store::server_key(&state.db, server).await?;
    }
    let claims = ticket_claims(&state, &user, &audience, key.as_deref());
    let ticket = state.signer.sign(&claims);
    let expires_in = TICKET_SECONDS;
    Ok(Json(JoinTicket {
        ticket,
        expires_in,
        key,
    }))
}

/// A problem report from the launcher: a bug ticket in the player's name.
pub async fn report(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Json(body): Json<ProblemReport>,
) -> ApiResult<(StatusCode, Json<ReportSent>)> {
    let id = crate::features::support::open_ticket(&state, &user, &body.subject, "bug", &body.body)
        .await?;
    let number = store::ticket_number(&state.db, id).await?;
    let url = state.config.link(&format!("/support/{id}"));
    Ok((StatusCode::CREATED, Json(ReportSent { id, number, url })))
}
