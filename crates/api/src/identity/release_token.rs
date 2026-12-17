// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Release tooling: `Authorization: Bearer <PORTAL_RELEASE_TOKEN>`.

use axum::extract::FromRequestParts;
use axum::http::header;
use axum::http::request::Parts;

use crate::platform::crypto;
use crate::platform::error::ApiError;
use crate::state::AppState;

/// The request carries the release token.
pub struct ReleaseTool;

impl FromRequestParts<AppState> for ReleaseTool {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let expected = state
            .config
            .release_token
            .as_ref()
            .ok_or(ApiError::Unavailable("release registration"))?;
        let given = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|header| header.to_str().ok())
            .and_then(|header| header.strip_prefix("Bearer "))
            .unwrap_or_default();
        if crypto::same(
            &crypto::sha256(given.as_bytes()),
            &crypto::sha256(expected.as_bytes()),
        ) {
            Ok(ReleaseTool)
        } else {
            Err(ApiError::Unauthorized)
        }
    }
}
