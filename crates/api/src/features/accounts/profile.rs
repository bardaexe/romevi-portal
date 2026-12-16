// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! What others see of the account: nickname, about text, privacy choices, profile picture.

use axum::Json;
use axum::extract::{Multipart, State};
use uuid::Uuid;

use super::avatar;
use super::model::ProfileChange;
use super::store;
use crate::features::chat;
use crate::identity::{Auth, Privacy, User, user};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::{upload, validate};
use crate::state::AppState;

/// The most characters in an "about" text.
const ABOUT_MAX: usize = 1000;

pub async fn update_profile(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<ProfileChange>,
) -> ApiResult<Json<User>> {
    let nickname = match &body.nickname {
        Some(nickname) => validate::nickname(nickname)?,
        None => user.nickname.clone(),
    };
    let about = match &body.about {
        Some(about) => validate::text(about, "invalid_about", 0, ABOUT_MAX)?,
        None => user.about.clone(),
    };
    store::update_profile(&state.db, user.id, &nickname, &about).await?;
    if nickname != user.nickname {
        chat::profile_changed(&state, user.id);
    }
    Ok(Json(User {
        nickname,
        about,
        ..user
    }))
}

/// `everyone`, `friends` or `nobody` for the three parts of a profile; `everyone` or `nobody`
/// for friend requests; `friends` or `nobody` for messages.
fn check_privacy(privacy: &Privacy) -> ApiResult<()> {
    let audience = |value: &str| matches!(value, "everyone" | "friends" | "nobody");
    if !audience(&privacy.show_about)
        || !audience(&privacy.show_servers)
        || !audience(&privacy.show_assets)
    {
        return Err(ApiError::bad(
            "invalid_privacy",
            "choose everyone, friends or nobody",
        ));
    }
    if !matches!(privacy.friend_requests.as_str(), "everyone" | "nobody")
        || !matches!(privacy.messages.as_str(), "friends" | "nobody")
    {
        return Err(ApiError::bad(
            "invalid_privacy",
            "friend requests are everyone or nobody; messages are friends or nobody",
        ));
    }
    Ok(())
}

/// Who sees your about text, servers and assets, whether strangers can send you friend
/// requests, and whether friends can message you.
pub async fn update_privacy(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<Privacy>,
) -> ApiResult<Json<User>> {
    check_privacy(&body)?;
    store::update_privacy(&state.db, user.id, &body).await?;
    Ok(Json(User {
        privacy: body,
        ..user
    }))
}

/// A new profile picture: multipart `file` (PNG, JPEG, WebP or GIF, at most 4 MB). Needs a
/// confirmed email. The answer is the account with its new `avatar_url`.
pub async fn set_avatar(
    State(state): State<AppState>,
    Auth(user): Auth,
    form: Multipart,
) -> ApiResult<Json<User>> {
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    let bytes = upload::field(form, "file", "choose a picture").await?;
    if bytes.len() > avatar::MAX_BYTES {
        return Err(ApiError::TooLarge);
    }
    let png = tokio::task::spawn_blocking(move || avatar::normalize(&bytes))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|why| ApiError::bad("invalid_picture", why))?;
    let tag = avatar::tag();
    state.storage.put(&avatar::key(user.id, &tag), png).await?;
    let old = store::replace_avatar(&state.db, user.id, Some(&tag)).await?;
    forget_avatar(&state, user.id, old);
    chat::profile_changed(&state, user.id);
    let avatar_url = Some(user::avatar_path(user.id, &tag));
    Ok(Json(User {
        avatar: Some(tag),
        avatar_url,
        ..user
    }))
}

pub async fn remove_avatar(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<User>> {
    store::replace_avatar(&state.db, user.id, None).await?;
    forget_avatar(&state, user.id, user.avatar.clone());
    chat::profile_changed(&state, user.id);
    Ok(Json(User {
        avatar: None,
        avatar_url: None,
        ..user
    }))
}

/// Deletes a replaced or removed picture from storage, in the background.
pub fn forget_avatar(state: &AppState, user: Uuid, tag: Option<String>) {
    let Some(tag) = tag.filter(|candidate| avatar::is_tag(candidate)) else {
        return;
    };
    let storage = state.storage.clone();
    tokio::spawn(async move {
        let key = avatar::key(user, &tag);
        if let Err(error) = storage.delete(&key).await {
            tracing::warn!(%error, key, "could not delete a profile picture");
        }
    });
}
