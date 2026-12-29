// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Keeping the account safe: email, password, sessions, launcher sign-ins, and deleting it.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use time::format_description::well_known::Rfc3339;
use uuid::Uuid;
use zeroize::Zeroizing;

use super::model::{
    ChangeEmail, ChangePassword, ConfirmSession, DeleteAccount, LauncherSignIn, SessionInfo,
};
use super::profile::forget_avatar;
use super::signup::send_verification;
use super::store;
use crate::identity::{Auth, User, audit, confirmed, session, user};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// Checks the current password; the hash it was checked against. An account without a password is
/// refused: the session alone proves nothing.
async fn confirm_password(
    state: &AppState,
    user: &User,
    password: Option<Zeroizing<String>>,
) -> ApiResult<String> {
    if !user.has_password {
        return Err(confirmed::no_password());
    }
    check(&state.limits.login_account, &user.username)?;
    let hash = store::password_hash(&state.db, user.id).await?;
    match hash {
        Some(hash)
            if crypto::verify_password(password.unwrap_or_default(), Some(hash.clone()))
                .await? =>
        {
            Ok(hash)
        }
        _ => Err(wrong_password()),
    }
}

fn wrong_password() -> ApiError {
    ApiError::denied("invalid_password", "the current password is wrong")
}

/// Confirms this session with the password, for a while: what dangerous actions ask for.
pub async fn confirm(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<ConfirmSession>,
) -> ApiResult<Json<Value>> {
    let proved = confirm_password(&state, &user, Some(body.password)).await?;
    let until = confirmed::confirm(&state.db, &user, &proved)
        .await?
        .ok_or_else(wrong_password)?;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "session.confirmed",
        json!({}),
    )
    .await;
    let until = until.format(&Rfc3339).map_err(anyhow::Error::from)?;
    Ok(Json(json!({ "confirmed_until": until })))
}

pub async fn change_email(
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
    store::change_email(&state.db, user.id, &email).await?;
    state.names.add(None, Some(&email));
    send_verification(&state, user.id, &email).await?;
    audit(&state, Some(user.id), Some(ip), "email.changed", json!({})).await;
    Ok(Json(user::by_id(&state.db, user.id).await?))
}

/// Changes the password and ends every other session, and what was confirmed with the old one.
pub async fn change_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<ChangePassword>,
) -> ApiResult<StatusCode> {
    confirm_password(&state, &user, body.current_password).await?;
    validate::password(&body.new_password, &user.username)?;
    let hash = crypto::hash_password(body.new_password).await?;
    let mut tx = state.db.begin().await?;
    store::set_password(&mut tx, user.id, &hash).await?;
    store::end_sessions(&mut tx, user.id, Some(user.session_id)).await?;
    confirmed::end(&mut tx, &user).await?;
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

pub async fn sessions(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<SessionInfo>>> {
    Ok(Json(
        store::sessions(&state.db, user.id, user.session_id).await?,
    ))
}

pub async fn end_session(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    if !store::end_session(&state.db, id, user.id).await? {
        return Err(ApiError::NotFound);
    }
    let response = StatusCode::NO_CONTENT.into_response();
    Ok(if id == user.session_id {
        session::signed_out(response)
    } else {
        response
    })
}

/// Signs out everywhere else, launchers included.
pub async fn end_other_sessions(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<StatusCode> {
    let mut connection = state.db.acquire().await?;
    store::end_sessions(&mut connection, user.id, Some(user.session_id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// The launchers signed in to the account, for the account page.
pub async fn launcher_signins(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Vec<LauncherSignIn>>> {
    Ok(Json(store::launcher_signins(&state.db, user.id).await?))
}

/// Signs one launcher out.
pub async fn end_launcher_signin(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if !store::end_launcher_signin(&state.db, id, user.id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Deletes the account and everything it owns (servers, assets, tickets). Asset files and the
/// player's telemetry are removed from storage after the rows are gone.
pub async fn delete_account(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<DeleteAccount>,
) -> ApiResult<Response> {
    if body.confirm.trim().to_lowercase() != user.username {
        return Err(ApiError::bad("confirm", "type your username to confirm"));
    }
    confirm_password(&state, &user, body.password).await?;
    remove_account(&state, &user).await?;
    audit(
        &state,
        None,
        Some(ip),
        "account.deleted",
        json!({ "user_id": user.id }),
    )
    .await;
    Ok(session::signed_out(StatusCode::NO_CONTENT.into_response()))
}

/// The rows first (the schema's cascades take what the account owns), then what lives outside
/// the database: its picture, chat, telemetry and asset files.
async fn remove_account(state: &AppState, user: &User) -> ApiResult<()> {
    let files = store::asset_files(&state.db, user.id).await?;
    // Its direct conversations go with it (groups it owns go with their owner).
    let conversations = crate::features::chat::conversations_of(state, user.id).await?;
    let direct: Vec<Uuid> = conversations
        .iter()
        .filter(|(_, gone)| *gone)
        .map(|(id, _)| *id)
        .collect();
    store::delete_direct_conversations(&state.db, &direct).await?;
    // Before the account goes, so it can't be forgotten; passed on only once it is gone.
    crate::features::guard::account_deleted(state, user.id).await?;
    store::delete_user(&state.db, user.id).await?;
    forget_avatar(state, user.id, user.avatar.clone());
    crate::features::chat::account_deleted(state, user.id, conversations);
    crate::features::telemetry::account_deleted(state, user.id);
    delete_files_later(state, files);
    Ok(())
}

/// Deletes asset files from storage, in the background.
fn delete_files_later(state: &AppState, keys: Vec<String>) {
    let storage = state.storage.clone();
    tokio::spawn(async move {
        for key in keys {
            if let Err(error) = storage.delete(&key).await {
                tracing::warn!(%error, key, "could not delete an asset file");
            }
        }
    });
}
