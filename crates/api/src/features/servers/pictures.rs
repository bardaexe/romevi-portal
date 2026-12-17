// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's logo and banner, as its owner uploads them.

use axum::Json;
use axum::extract::{Multipart, Path, State};
use uuid::Uuid;

use super::model::Server;
use super::routes::fetch;
use super::store;
use crate::features::listing::{self, Kind};
use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::{picture, upload};
use crate::state::AppState;

/// The upload, drawn again at the kind's size.
async fn draw(kind: Kind, form: Multipart) -> ApiResult<Vec<u8>> {
    let bytes = upload::field(form, "file", "choose a picture").await?;
    if bytes.is_empty() || bytes.len() > picture::MAX_BYTES {
        return Err(ApiError::TooLarge);
    }
    let shape = kind.shape();
    tokio::task::spawn_blocking(move || picture::normalize(&bytes, shape))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|why| ApiError::bad("invalid_picture", why))
}

/// The server's logo or banner: multipart `file` (PNG, JPEG, WebP or GIF, at most 4 MB), cropped
/// from its centre and drawn again at the kind's size. Needs a confirmed email.
pub async fn set_picture(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, kind)): Path<(Uuid, String)>,
    form: Multipart,
) -> ApiResult<Json<Server>> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    fetch(&state, user.id, id).await?;
    let drawn = draw(kind, form).await?;
    let tag = picture::tag();
    state.storage.put(&kind.key(id, &tag), drawn).await?;
    let Some(old) = store::set_picture(&state.db, user.id, id, kind.name(), &tag).await? else {
        // Deleted meanwhile: the new picture belongs to nothing.
        forget_picture(&state, kind.key(id, &tag)).await;
        return Err(ApiError::NotFound);
    };
    if let Some(old) = old.filter(|old| *old != tag) {
        forget_picture(&state, kind.key(id, &old)).await;
    }
    listing::changed(&state).await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

pub async fn remove_picture(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, kind)): Path<(Uuid, String)>,
) -> ApiResult<Json<Server>> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    let Some(old) = store::remove_picture(&state.db, user.id, id, kind.name()).await? else {
        return Err(ApiError::NotFound);
    };
    if let Some(old) = old {
        forget_picture(&state, kind.key(id, &old)).await;
    }
    listing::changed(&state).await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

async fn forget_picture(state: &AppState, key: String) {
    if let Err(error) = state.storage.delete(&key).await {
        tracing::warn!(%error, "removing a replaced server picture");
    }
}
