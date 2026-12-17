// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's access token: `Authorization: Bearer romevi_at_…`, issued by the portal's
//! OAuth 2.0 server (`features::oauth`) with the `launcher` scope. Only the launcher's own
//! endpoints and a few reads accept it, never the rest of the browser API: a stolen token cannot
//! change a password, an email or delete an account.

use axum::extract::FromRequestParts;
use axum::http::HeaderMap;
use axum::http::header;
use axum::http::request::Parts;

use crate::identity::user::{USER_COLUMNS, User};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Access tokens start with this, so a leaked one is recognisable (and scannable).
pub const ACCESS_PREFIX: &str = "romevi_at_";

/// What a client may ask for. `launcher`: who the person is, their benchmark sessions, joining
/// servers as them.
pub const SCOPE_LAUNCHER: &str = "launcher";
/// The longest access token read; ours are shorter.
const TOKEN_MAX: usize = 128;

/// A launcher signed in for this user (an access token with the `launcher` scope); 401
/// otherwise. `session_id` is the grant's id.
pub struct LauncherAuth(pub User);

/// The access token in `Authorization: Bearer …`, if the request carries one.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .and_then(|header| header.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|token| token.starts_with(ACCESS_PREFIX) && token.len() <= TOKEN_MAX)
}

/// The person the request's access token speaks for, if it is live and was granted `scope`.
/// `session_id` is the grant's id.
pub async fn user_for(
    headers: &HeaderMap,
    state: &AppState,
    scope: &str,
) -> ApiResult<Option<User>> {
    let Some(token) = bearer(headers) else {
        return Ok(None);
    };
    let hash = crypto::sha256(token.as_bytes());
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, g.id AS session_id FROM oauth_access_tokens a \
         JOIN oauth_grants g ON g.id = a.grant_id JOIN users u ON u.id = g.user_id \
         WHERE a.token_hash = $1 AND a.expires_at > now() AND g.expires_at > now() AND u.disabled_at IS NULL \
         AND $2 = ANY(string_to_array(g.scope, ' '))"
    ))
    .bind(&hash[..])
    .bind(scope)
    .fetch_optional(&state.db)
    .await?)
}

/// The launcher's user, if the request carries a live launcher token.
pub async fn load(headers: &HeaderMap, state: &AppState) -> ApiResult<Option<User>> {
    user_for(headers, state, SCOPE_LAUNCHER).await
}

impl FromRequestParts<AppState> for LauncherAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        load(&parts.headers, state)
            .await?
            .map(LauncherAuth)
            .ok_or(ApiError::Unauthorized)
    }
}
