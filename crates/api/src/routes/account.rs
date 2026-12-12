//! The signed-in person's own account: profile, email, password, sessions, deletion.

use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::avatar;
use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::{self, ClientIp};
use crate::limits::check;
use crate::routes::auth::{self as auth_routes, taken};
use crate::session::{self, Auth, User};
use crate::state::AppState;
use crate::validate;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/profile", patch(update_profile))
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
}

#[derive(Deserialize)]
struct Profile {
    nickname: String,
}

async fn update_profile(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<Profile>,
) -> ApiResult<Json<User>> {
    let nickname = validate::nickname(&body.nickname)?;
    sqlx::query("UPDATE users SET nickname = $2, updated_at = now() WHERE id = $1")
        .bind(user.id)
        .bind(&nickname)
        .execute(&state.db)
        .await?;
    Ok(Json(User { nickname, ..user }))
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
    let avatar_url = Some(format!("/api/v1/public/avatars/{}/{tag}", user.id));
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
    session::audit(&state, Some(user.id), Some(ip), "email.changed", json!({})).await;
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
    session::audit(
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

/// Deletes the account and everything it owns (servers, assets, tickets). Asset files are
/// removed from storage after the rows are gone.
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
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?;
    session::audit(
        &state,
        None,
        Some(ip),
        "account.deleted",
        json!({ "user_id": user.id }),
    )
    .await;
    forget_avatar(&state, user.id, user.avatar.clone());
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
