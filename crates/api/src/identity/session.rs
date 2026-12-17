// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Signed-in sessions. The browser holds a random token in an HttpOnly cookie; the database holds
//! its SHA-256. Signing out, a password change or an admin can end a session at once, which a
//! self-contained token (a JWT) could not do.

use std::time::Duration;

use axum::extract::FromRequestParts;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::request::Parts;
use axum::response::Response;
use uuid::Uuid;

use crate::identity::user::{USER_COLUMNS, User};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::{ClientIp, cookie, set_cookie, user_agent};
use crate::platform::recent::Recent;
use crate::state::AppState;

/// Housekeeping (`app::jobs`): expired sessions.
pub const CLEANUP: &[(&str, &str)] =
    &[("sessions", "DELETE FROM sessions WHERE expires_at < now()")];

pub const COOKIE: &str = "__Host-romevi_session";

/// A signed-in user; rejects the request with 401 otherwise.
pub struct Auth(pub User);

/// The user when signed in.
pub struct MaybeAuth(pub Option<User>);

/// The browser session's user, if the request carries a live session cookie.
pub(crate) async fn load(parts: &Parts, state: &AppState) -> ApiResult<Option<User>> {
    let Some(token) = cookie(&parts.headers, COOKIE) else {
        return Ok(None);
    };
    if token.len() > TOKEN_MAX {
        return Ok(None);
    }
    let hash = crypto::sha256(token.as_bytes());
    let user = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, s.id AS session_id FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = $1 AND s.expires_at > now() AND u.disabled_at IS NULL"
    ))
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    if let Some(user) = &user {
        touch(state, user.session_id).await;
    }
    Ok(user)
}

/// How often a session's use is recorded.
const TOUCH_EVERY: Duration = Duration::from_secs(5 * 60);
/// The most sessions remembered as touched.
const TOUCHED_MAX: usize = 100_000;
/// The longest session token read; ours are shorter.
const TOKEN_MAX: usize = 128;

/// The sessions touched lately, for `AppState`: one entry per signed-in browser.
pub fn touched() -> Recent<Uuid> {
    Recent::new(TOUCH_EVERY, TOUCHED_MAX)
}

/// Records that a session is in use: at most one write per session per five minutes, and no
/// query at all inside that time on this instance. A failed write is not the request's failure.
async fn touch(state: &AppState, id: Uuid) {
    if !state.sessions_touched.due(id, ()) {
        return;
    }
    let touched = sqlx::query(
        "UPDATE sessions SET last_seen_at = now() WHERE id = $1 AND last_seen_at < now() - interval '5 minutes'",
    )
    .bind(id)
    .execute(&state.db)
    .await;
    if let Err(error) = touched {
        tracing::warn!(%error, "could not record a session's use");
        state.sessions_touched.forget(&id);
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        load(parts, state)
            .await?
            .map(Auth)
            .ok_or(ApiError::Unauthorized)
    }
}

impl FromRequestParts<AppState> for MaybeAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(MaybeAuth(load(parts, state).await?))
    }
}

/// Starts a session; the result is the `Set-Cookie` header to send.
pub async fn start(
    state: &AppState,
    user_id: Uuid,
    ip: ClientIp,
    headers: &HeaderMap,
) -> ApiResult<HeaderValue> {
    let (token, hash) = crypto::token("");
    let lifetime = state.config.session_lifetime;
    sqlx::query(
        "INSERT INTO sessions (id, token_hash, user_id, expires_at, ip, user_agent) \
         VALUES ($1, $2, $3, now() + make_interval(secs => $4), $5::inet, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(&hash[..])
    .bind(user_id)
    .bind(lifetime.as_secs() as f64)
    .bind(ip.0.to_string())
    .bind(user_agent(headers))
    .execute(&state.db)
    .await?;
    Ok(set_cookie(COOKIE, &token, lifetime.as_secs()))
}

/// The response with a `Set-Cookie` added.
pub fn with_cookie(mut response: Response, cookie: HeaderValue) -> Response {
    response.headers_mut().append(header::SET_COOKIE, cookie);
    response
}

/// The response with the session cookie cleared.
pub fn signed_out(response: Response) -> Response {
    with_cookie(response, crate::platform::http::clear_cookie(COOKIE))
}
