// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Hosted assets are for ROME VI developers for now (the developer role; admins hold every role).
//! Anyone else, signed in or not, gets the 404 an unknown route gets, so the feature is not
//! advertised.

use axum::extract::FromRequestParts;
use axum::http::request::Parts;

use crate::identity::{MaybeAuth, User, role};
use crate::platform::error::ApiError;
use crate::state::AppState;

/// A signed-in user with the developer role; 404 for everyone else.
pub struct Developer(pub User);

impl FromRequestParts<AppState> for Developer {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        match MaybeAuth::from_request_parts(parts, state).await? {
            MaybeAuth(Some(user)) if user.has_role(role::DEVELOPER) => Ok(Developer(user)),
            _ => Err(ApiError::NotFound),
        }
    }
}
