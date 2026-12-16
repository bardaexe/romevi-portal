// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Profile pictures, which anyone may see (`/public/avatars/{user}/{tag}`).

use axum::extract::{Path, State};
use axum::response::Response;
use uuid::Uuid;

use super::{avatar, store};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::immutable_picture;
use crate::state::AppState;

/// A profile picture. Its address changes with the picture, so it is cached for a year.
pub async fn avatar(
    State(state): State<AppState>,
    Path((user, tag)): Path<(Uuid, String)>,
) -> ApiResult<Response> {
    if !avatar::is_tag(&tag) {
        return Err(ApiError::NotFound);
    }
    if store::avatar_tag(&state.db, user).await?.as_deref() != Some(tag.as_str()) {
        return Err(ApiError::NotFound);
    }
    let png = state
        .storage
        .get(&avatar::key(user, &tag))
        .await
        .map_err(|_| ApiError::NotFound)?;
    Ok(immutable_picture("image/png", png))
}
