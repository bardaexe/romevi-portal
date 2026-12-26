// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's handlers.

use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde_json::json;
use time::OffsetDateTime;

use super::model::{JoinRequest, JoinTicket, LauncherUser, ProblemReport, ReportSent};
use super::store;
use crate::features::guard;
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

/// What a join ticket says: which account the player is and for which server (and its key, when
/// known), nothing else about them. It goes through the player's PC, so a server asks the portal
/// itself for what it may know of a player (`POST /game/players`, `/game/profiles`).
fn ticket_claims(
    state: &AppState,
    user: &User,
    audience: &str,
    key: Option<&str>,
    id: &str,
) -> serde_json::Value {
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let mut claims = json!({
        "iss": state.config.link(""),
        "aud": audience,
        "sub": user.id,
        "iat": now,
        "exp": now + TICKET_SECONDS,
        "jti": id,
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
    let id = ticket_id();
    let request = guard::JoinRequest {
        ticket: &id,
        user: &user,
        ip,
        server: body.server,
        session: body.guard_session,
    };
    let admission = guard::admit(&state, request).await?;
    let mut key = None;
    if let Some(server) = body.server {
        crate::features::profile_sharing::joined(&state, user.id, server).await?;
        key = store::server_key(&state.db, server).await?;
    }
    let mut claims = ticket_claims(&state, &user, &audience, key.as_deref(), &id);
    admission.add_claims(&mut claims);
    let ticket = state.signer.sign(&claims);
    let expires_in = TICKET_SECONDS;
    Ok(Json(JoinTicket {
        ticket,
        expires_in,
        key,
        guard: admission.level().to_owned(),
        guard_pass_until: admission.pass_until(),
        project_test: admission.project_test(),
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
