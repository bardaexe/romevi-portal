// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Signing in and out, and a forgotten password.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;
use uuid::Uuid;

use super::model::{Forgot, Login, Me, Reset};
use super::store::{self, Purpose};
use crate::identity::{MaybeAuth, audit, session, user};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::{check, check_address};
use crate::platform::mail::{self, Mail};
use crate::platform::validate;
use crate::state::AppState;

/// The longest login tried: an email address (a username is shorter).
const LOGIN_MAX: usize = crate::platform::validate::EMAIL_MAX;
/// The longest password tried; anything longer is wrong without spending a hash on it.
const PASSWORD_TRIED_MAX: usize = 1024;

fn wrong() -> ApiError {
    ApiError::denied("invalid_credentials", "wrong username, email or password")
}

pub async fn login(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    Json(body): Json<Login>,
) -> ApiResult<Response> {
    check_address(&state.limits.auth, ip.0)?;
    let login = body.login.trim().to_lowercase();
    if login.is_empty() || login.len() > LOGIN_MAX || body.password.len() > PASSWORD_TRIED_MAX {
        return Err(wrong());
    }
    check(&state.limits.login_account, &login)?;
    let id = check_password(&state, ip, &login, body).await?;
    let cookie = session::start(&state, id, ip, &headers).await?;
    audit(
        &state,
        Some(id),
        Some(ip),
        "login",
        json!({ "method": "password" }),
    )
    .await;
    let user = user::by_id(&state.db, id).await?;
    Ok(session::with_cookie(
        Json(Me { user: Some(user) }).into_response(),
        cookie,
    ))
}

/// The account `login` names, when the password is its own and the account is not disabled.
async fn check_password(
    state: &AppState,
    ip: ClientIp,
    login: &str,
    body: Login,
) -> ApiResult<Uuid> {
    let (id, hash, disabled) = match store::login(&state.db, login).await? {
        Some((id, hash, disabled)) => (Some(id), hash, disabled),
        None => (None, None, false),
    };
    // Always verify against something, so a missing account is as slow as a wrong password.
    let ok = crypto::verify_password(body.password, hash).await?;
    let (Some(id), true) = (id, ok) else {
        audit(state, id, Some(ip), "login.failed", json!({})).await;
        return Err(wrong());
    };
    if disabled {
        return Err(ApiError::Forbidden(
            "this account is disabled; contact support",
        ));
    }
    Ok(id)
}

pub async fn logout(
    State(state): State<AppState>,
    MaybeAuth(user): MaybeAuth,
) -> ApiResult<Response> {
    if let Some(user) = user {
        store::end_session(&state.db, user.session_id, user.id).await?;
    }
    Ok(session::signed_out(StatusCode::NO_CONTENT.into_response()))
}

pub async fn me(MaybeAuth(user): MaybeAuth) -> Json<Me> {
    Json(Me { user })
}

/// Always answers 204, so it cannot tell anyone whether an account exists.
pub async fn forgot_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<Forgot>,
) -> ApiResult<StatusCode> {
    check_address(&state.limits.auth, ip.0)?;
    let Ok(email) = validate::email(&body.email) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if check(&state.limits.email_sends, &email).is_err() {
        return Ok(StatusCode::NO_CONTENT);
    }
    if let Some(user_id) = store::enabled_by_email(&state.db, &email).await? {
        send_reset(&state, user_id, email).await?;
        audit(
            &state,
            Some(user_id),
            Some(ip),
            "password.reset_requested",
            json!({}),
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Emails a link that sets a new password (an hour, single use).
async fn send_reset(state: &AppState, user_id: Uuid, email: String) -> ApiResult<()> {
    let (token, hash) = crypto::token("");
    store::insert_email_token(&state.db, &hash, user_id, Purpose::Reset, &email).await?;
    let link = state.config.link(&format!("/reset-password?token={token}"));
    let (subject, body) = mail::reset_password(&link);
    state.mailer.send(Mail {
        to: email,
        subject,
        body,
    });
    Ok(())
}

/// Sets a new password from an emailed link, ends every session, and confirms the email (the
/// link proved the person reads it).
pub async fn reset_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<Reset>,
) -> ApiResult<StatusCode> {
    check_address(&state.limits.auth, ip.0)?;
    let hash = crypto::sha256(body.token.trim().as_bytes());
    let mut tx = state.db.begin().await?;
    let Some((user_id, email, username)) = store::take_reset_token(&mut tx, &hash).await? else {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is invalid or expired; ask for a new one",
        ));
    };
    validate::password(&body.password, &username)?;
    let password_hash = crypto::hash_password(body.password).await?;
    store::reset_password(&mut tx, user_id, &password_hash, &email).await?;
    tx.commit().await?;
    audit(&state, Some(user_id), Some(ip), "password.reset", json!({})).await;
    Ok(StatusCode::NO_CONTENT)
}
