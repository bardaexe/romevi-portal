// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The signed-in person's own account: profile, email, password, sessions, deletion.

use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::avatar;
use crate::identity::{Auth, Privacy, User, audit, session};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::{self, ClientIp};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::routes::auth::{self as auth_routes, taken};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/profile", patch(update_profile))
        .route("/privacy", put(update_privacy))
        .route(
            "/avatar",
            post(set_avatar)
                .delete(remove_avatar)
                .layer(DefaultBodyLimit::max(avatar::MAX_BYTES + 64 * 1024)),
        )
        .route("/email", post(change_email))
        .route("/password", post(change_password))
        .route("/sessions", get(sessions))
        .route("/sessions/{id}", delete(end_session))
        .route("/sessions/others", delete(end_other_sessions))
        .route("/", delete(delete_account))
        .merge(crate::routes::profiles::account_routes())
}

/// What changes; a field left out stays.
#[derive(Deserialize)]
struct Profile {
    nickname: Option<String>,
    /// A few lines about yourself, on your profile (at most 1000 characters; empty clears it).
    about: Option<String>,
}

async fn update_profile(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<Profile>,
) -> ApiResult<Json<User>> {
    let nickname = match &body.nickname {
        Some(n) => validate::nickname(n)?,
        None => user.nickname.clone(),
    };
    let about = match &body.about {
        Some(a) => validate::text(a, "invalid_about", 0, 1000)?,
        None => user.about.clone(),
    };
    sqlx::query("UPDATE users SET nickname = $2, about = $3, updated_at = now() WHERE id = $1")
        .bind(user.id)
        .bind(&nickname)
        .bind(&about)
        .execute(&state.db)
        .await?;
    if nickname != user.nickname {
        crate::chat::profile_changed(&state, user.id);
    }
    Ok(Json(User {
        nickname,
        about,
        ..user
    }))
}

/// Who sees your about text, servers and assets (`everyone`, `friends`, `nobody`), whether
/// strangers can send you friend requests (`everyone`, `nobody`), and whether friends can
/// message you (`friends`, `nobody`).
async fn update_privacy(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<Privacy>,
) -> ApiResult<Json<User>> {
    let audience = |v: &str| matches!(v, "everyone" | "friends" | "nobody");
    if !audience(&body.show_about) || !audience(&body.show_servers) || !audience(&body.show_assets)
    {
        return Err(ApiError::bad(
            "invalid_privacy",
            "choose everyone, friends or nobody",
        ));
    }
    if !matches!(body.friend_requests.as_str(), "everyone" | "nobody")
        || !matches!(body.messages.as_str(), "friends" | "nobody")
    {
        return Err(ApiError::bad(
            "invalid_privacy",
            "friend requests are everyone or nobody; messages are friends or nobody",
        ));
    }
    sqlx::query(
        "UPDATE users SET show_about = $2, show_servers = $3, show_assets = $4, friend_requests = $5, messages = $6, \
         updated_at = now() WHERE id = $1",
    )
    .bind(user.id)
    .bind(&body.show_about)
    .bind(&body.show_servers)
    .bind(&body.show_assets)
    .bind(&body.friend_requests)
    .bind(&body.messages)
    .execute(&state.db)
    .await?;
    Ok(Json(User {
        privacy: body,
        ..user
    }))
}

/// A new profile picture: multipart `file` (PNG, JPEG, WebP or GIF, at most 4 MB). Needs a
/// confirmed email. The answer is the account with its new `avatar_url`.
async fn set_avatar(
    State(state): State<AppState>,
    Auth(user): Auth,
    mut form: Multipart,
) -> ApiResult<Json<User>> {
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    let mut file = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| ApiError::bad("invalid_upload", "the upload was cut off; try again"))?
    {
        if field.name() == Some("file") {
            let bytes = field.bytes().await.map_err(|e| match e.status() {
                StatusCode::PAYLOAD_TOO_LARGE => ApiError::TooLarge,
                _ => ApiError::bad("invalid_upload", "the upload was cut off; try again"),
            })?;
            file = Some(bytes);
        }
    }
    let bytes = file.ok_or_else(|| ApiError::bad("invalid_upload", "choose a picture"))?;
    if bytes.len() > avatar::MAX_BYTES {
        return Err(ApiError::TooLarge);
    }
    let png = tokio::task::spawn_blocking(move || avatar::normalize(&bytes))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|why| ApiError::bad("invalid_picture", why))?;
    let tag = avatar::tag();
    state.storage.put(&avatar::key(user.id, &tag), png).await?;
    let old: Option<String> = sqlx::query_scalar(
        "WITH old AS (SELECT avatar FROM users WHERE id = $1 FOR UPDATE) \
         UPDATE users SET avatar = $2, updated_at = now() WHERE id = $1 RETURNING (SELECT avatar FROM old)",
    )
    .bind(user.id)
    .bind(&tag)
    .fetch_one(&state.db)
    .await?;
    forget_avatar(&state, user.id, old);
    crate::chat::profile_changed(&state, user.id);
    let avatar_url = Some(crate::identity::user::avatar_path(user.id, &tag));
    Ok(Json(User {
        avatar: Some(tag),
        avatar_url,
        ..user
    }))
}

async fn remove_avatar(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<User>> {
    sqlx::query("UPDATE users SET avatar = NULL, updated_at = now() WHERE id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    forget_avatar(&state, user.id, user.avatar.clone());
    crate::chat::profile_changed(&state, user.id);
    Ok(Json(User {
        avatar: None,
        avatar_url: None,
        ..user
    }))
}

/// Deletes a replaced or removed picture from storage, in the background.
pub fn forget_avatar(state: &AppState, user: Uuid, tag: Option<String>) {
    let Some(tag) = tag.filter(|t| avatar::is_tag(t)) else {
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

/// Checks the current password when the account has one.
async fn confirm_password(
    state: &AppState,
    user: &User,
    password: Option<Zeroizing<String>>,
) -> ApiResult<()> {
    if !user.has_password {
        return Ok(());
    }
    check(&state.limits.login_account, &user.username)?;
    let hash: Option<String> = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
    let ok = crypto::verify_password(password.unwrap_or_default(), hash).await?;
    if ok {
        Ok(())
    } else {
        Err(ApiError::denied(
            "invalid_password",
            "the current password is wrong",
        ))
    }
}

#[derive(Deserialize)]
struct ChangeEmail {
    email: String,
    #[serde(default)]
    password: Option<Zeroizing<String>>,
}

async fn change_email(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<ChangeEmail>,
) -> ApiResult<Json<User>> {
    let email = validate::email(&body.email)?;
    if user.email.as_deref() == Some(email.as_str()) {
        return Ok(Json(user));
    }
    confirm_password(&state, &user, body.password).await?;
    sqlx::query(
        "UPDATE users SET email = $2, email_verified_at = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(user.id)
    .bind(&email)
    .execute(&state.db)
    .await
    .map_err(taken)?;
    state.names.add(None, Some(&email));
    auth_routes::send_verification(&state, user.id, &email).await?;
    audit(&state, Some(user.id), Some(ip), "email.changed", json!({})).await;
    Ok(Json(auth_routes::user_by_id(&state, user.id).await?))
}

#[derive(Deserialize)]
struct ChangePassword {
    #[serde(default)]
    current_password: Option<Zeroizing<String>>,
    new_password: Zeroizing<String>,
}

/// Sets or changes the password and ends every other session.
async fn change_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<ChangePassword>,
) -> ApiResult<StatusCode> {
    confirm_password(&state, &user, body.current_password).await?;
    validate::password(&body.new_password, &user.username)?;
    let hash = crypto::hash_password(body.new_password).await?;
    let mut tx = state.db.begin().await?;
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(user.id)
        .bind(&hash)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
        .bind(user.id)
        .bind(user.session_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "password.changed",
        json!({}),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct SessionInfo {
    id: Uuid,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    last_seen_at: OffsetDateTime,
    ip: Option<String>,
    user_agent: Option<String>,
    current: bool,
}

async fn sessions(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<SessionInfo>>> {
    Ok(Json(
        sqlx::query_as::<_, SessionInfo>(
            "SELECT id, created_at, last_seen_at, host(ip) AS ip, user_agent, id = $2 AS current \
             FROM sessions WHERE user_id = $1 AND expires_at > now() ORDER BY last_seen_at DESC LIMIT 100",
        )
        .bind(user.id)
        .bind(user.session_id)
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn end_session(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let gone = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    let response = StatusCode::NO_CONTENT.into_response();
    Ok(if id == user.session_id {
        session::with_cookie(response, http::clear_cookie(session::COOKIE))
    } else {
        response
    })
}

async fn end_other_sessions(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND id <> $2")
        .bind(user.id)
        .bind(user.session_id)
        .execute(&state.db)
        .await?;
    // Signing out everywhere else includes launchers.
    sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct DeleteAccount {
    #[serde(default)]
    password: Option<Zeroizing<String>>,
    /// The username, typed again.
    confirm: String,
}

/// Deletes the account and everything it owns (servers, assets, tickets). Asset files and the
/// player's telemetry are removed from storage after the rows are gone.
async fn delete_account(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<DeleteAccount>,
) -> ApiResult<Response> {
    if body.confirm.trim().to_lowercase() != user.username {
        return Err(ApiError::bad("confirm", "type your username to confirm"));
    }
    confirm_password(&state, &user, body.password).await?;
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT v.storage_key FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.owner_id = $1",
    )
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    // Its direct conversations go with it (groups it owns go with their owner).
    let conversations = crate::routes::messages::conversations_of(&state, user.id).await?;
    let direct: Vec<uuid::Uuid> = conversations
        .iter()
        .filter(|(_, gone)| *gone)
        .map(|(id, _)| *id)
        .collect();
    sqlx::query("DELETE FROM conversations WHERE kind = 'direct' AND id = ANY($1)")
        .bind(&direct)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    audit(
        &state,
        None,
        Some(ip),
        "account.deleted",
        json!({ "user_id": user.id }),
    )
    .await;
    forget_avatar(&state, user.id, user.avatar.clone());
    crate::routes::messages::account_deleted(&state, user.id, conversations);
    crate::routes::telemetry::account_deleted(&state, user.id);
    let storage = state.storage.clone();
    tokio::spawn(async move {
        for key in keys {
            if let Err(error) = storage.delete(&key).await {
                tracing::warn!(%error, key, "could not delete an asset file");
            }
        }
    });
    Ok(session::with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        http::clear_cookie(session::COOKIE),
    ))
}
