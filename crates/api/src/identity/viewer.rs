// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The browser or the launcher: a few endpoints (friends, downloads, the player's benchmark
//! sessions) answer both, the browser by its session cookie, the launcher by its access token.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::identity::user::User;
use crate::identity::{launcher_token, session};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Signed in to the portal, or the launcher with its token; 401 otherwise.
pub struct Viewer(pub User);

/// The browser session's user, else the launcher's, else no one. A launcher token that is not
/// (or no longer) live is refused with 401, so the launcher signs in again rather than silently
/// being treated as no one.
pub struct MaybeViewer(pub Option<User>);

async fn load(parts: &Parts, state: &AppState) -> ApiResult<Option<User>> {
    if let Some(user) = session::load(parts, state).await? {
        return Ok(Some(user));
    }
    if launcher_token::bearer(&parts.headers).is_none() {
        return Ok(None);
    }
    match launcher_token::load(&parts.headers, state).await? {
        Some(user) => Ok(Some(user)),
        None => Err(ApiError::Unauthorized),
    }
}

impl FromRequestParts<AppState> for Viewer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        load(parts, state)
            .await?
            .map(Viewer)
            .ok_or(ApiError::Unauthorized)
    }
}

impl FromRequestParts<AppState> for MaybeViewer {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        Ok(MaybeViewer(load(parts, state).await?))
    }
}
