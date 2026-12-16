// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Sign up, sign in and out, email confirmation, password reset.

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::identity::{Auth, MaybeAuth, USER_COLUMNS, User, audit, session};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult, is_unique};
use crate::platform::http::{self, ClientIp};
use crate::platform::limits::check;
use crate::platform::mail::{self, Mail};
use crate::platform::validate;
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/register", post(register))
        .route("/login", post(login))
        .route("/logout", post(logout))
        .route("/me", get(me))
        .route("/availability", get(availability))
        .route("/email/verify", post(verify_email))
        .route("/email/resend", post(resend_verification))
        .route("/password/forgot", post(forgot_password))
        .route("/password/reset", post(reset_password))
}

#[derive(Serialize)]
pub struct Me {
    pub user: Option<User>,
}

pub async fn user_by_id(state: &AppState, id: Uuid) -> ApiResult<User> {
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, '00000000-0000-0000-0000-000000000000'::uuid AS session_id FROM users u WHERE u.id = $1"
    ))
    .bind(id)
    .fetch_one(&state.db)
    .await?)
}

/// Maps a unique-index violation on `users` to the field that is taken.
pub fn taken(e: sqlx::Error) -> ApiError {
    if is_unique(&e, "users_username_key") {
        ApiError::conflict("username_taken", "that username is taken")
    } else if is_unique(&e, "users_email_key") {
        ApiError::conflict("email_taken", "an account already uses that email")
    } else {
        e.into()
    }
}

#[derive(Deserialize)]
struct Register {
    username: String,
    email: String,
    nickname: String,
    password: Zeroizing<String>,
    /// "I am 18 or older": ROME VI is for adults only. Required; when it was given is stored, no
    /// birth date is asked.
    #[serde(default)]
    adult: bool,
}

async fn register(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    Json(body): Json<Register>,
) -> ApiResult<Response> {
    check(&state.limits.auth, &ip.0)?;
    if !body.adult {
        return Err(ApiError::bad(
            "age_not_confirmed",
            "ROME VI is for people 18 and older: confirm that you are 18 or older to sign up",
        ));
    }
    let username = validate::username(&body.username)?;
    let email = validate::email(&body.email)?;
    let nickname = validate::nickname(&body.nickname)?;
    validate::password(&body.password, &username)?;
    let hash = crypto::hash_password(body.password).await?;
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, username, email, nickname, password_hash, adult_confirmed_at) VALUES ($1, $2, $3, $4, $5, now())")
        .bind(id)
        .bind(&username)
        .bind(&email)
        .bind(&nickname)
        .bind(&hash)
        .execute(&state.db)
        .await
        .map_err(taken)?;
    state.names.add(Some(&username), Some(&email));
    send_verification(&state, id, &email).await?;
    audit(
        &state,
        Some(id),
        Some(ip),
        "account.created",
        json!({ "method": "password" }),
    )
    .await;
    let cookie = session::start(&state, id, ip, &headers).await?;
    let user = user_by_id(&state, id).await?;
    Ok(session::with_cookie(
        (StatusCode::CREATED, Json(Me { user: Some(user) })).into_response(),
        cookie,
    ))
}

#[derive(Deserialize)]
struct Login {
    /// A username or an email.
    login: String,
    password: Zeroizing<String>,
}

async fn login(
    State(state): State<AppState>,
    ip: ClientIp,
    headers: HeaderMap,
    Json(body): Json<Login>,
) -> ApiResult<Response> {
    check(&state.limits.auth, &ip.0)?;
    let login = body.login.trim().to_lowercase();
    if login.is_empty() || login.len() > 254 || body.password.len() > 1024 {
        return Err(ApiError::denied(
            "invalid_credentials",
            "wrong username, email or password",
        ));
    }
    check(&state.limits.login_account, &login)?;
    let row: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        "SELECT id, password_hash, disabled_at IS NOT NULL FROM users WHERE username = $1 OR email = $1",
    )
    .bind(&login)
    .fetch_optional(&state.db)
    .await?;
    let (id, hash, disabled) = match row {
        Some((id, hash, disabled)) => (Some(id), hash, disabled),
        None => (None, None, false),
    };
    // Always verify against something, so a missing account is as slow as a wrong password.
    let ok = crypto::verify_password(body.password, hash).await?;
    let (Some(id), true) = (id, ok) else {
        audit(&state, id, Some(ip), "login.failed", json!({})).await;
        return Err(ApiError::denied(
            "invalid_credentials",
            "wrong username, email or password",
        ));
    };
    if disabled {
        return Err(ApiError::Forbidden(
            "this account is disabled; contact support",
        ));
    }
    let cookie = session::start(&state, id, ip, &headers).await?;
    audit(
        &state,
        Some(id),
        Some(ip),
        "login",
        json!({ "method": "password" }),
    )
    .await;
    let user = user_by_id(&state, id).await?;
    Ok(session::with_cookie(
        Json(Me { user: Some(user) }).into_response(),
        cookie,
    ))
}

async fn logout(State(state): State<AppState>, MaybeAuth(user): MaybeAuth) -> ApiResult<Response> {
    if let Some(user) = user {
        sqlx::query("DELETE FROM sessions WHERE id = $1")
            .bind(user.session_id)
            .execute(&state.db)
            .await?;
    }
    Ok(session::with_cookie(
        StatusCode::NO_CONTENT.into_response(),
        http::clear_cookie(session::COOKIE),
    ))
}

async fn me(MaybeAuth(user): MaybeAuth) -> Json<Me> {
    Json(Me { user })
}

#[derive(Deserialize)]
struct AvailabilityQuery {
    username: Option<String>,
    email: Option<String>,
}

#[derive(Serialize)]
struct Availability {
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<bool>,
}

/// Whether a username and an email are free. The bloom filters answer "free" on their own; a
/// "maybe taken" is confirmed in the database (a filter can be wrong that way, never the other).
async fn availability(
    State(state): State<AppState>,
    ip: ClientIp,
    Query(q): Query<AvailabilityQuery>,
) -> ApiResult<Json<Availability>> {
    check(&state.limits.availability, &ip.0)?;
    let mut out = Availability {
        username: None,
        email: None,
    };
    if let Some(u) = q.username {
        let u = validate::username(&u)?;
        out.username = Some(if state.names.may_have_username(&u) {
            !sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)",
            )
            .bind(&u)
            .fetch_one(&state.db)
            .await?
        } else {
            true
        });
    }
    if let Some(e) = q.email {
        let e = validate::email(&e)?;
        out.email = Some(if state.names.may_have_email(&e) {
            !sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
                .bind(&e)
                .fetch_one(&state.db)
                .await?
        } else {
            true
        });
    }
    Ok(Json(out))
}

/// Emails `email` a link that confirms it (24 hours, single use).
pub async fn send_verification(state: &AppState, user_id: Uuid, email: &str) -> ApiResult<()> {
    if check(&state.limits.email_sends, &email.to_owned()).is_err() {
        // Quietly skip: the person can ask again in a few minutes.
        return Ok(());
    }
    let (token, hash) = crypto::token("");
    sqlx::query(
        "INSERT INTO email_tokens (token_hash, user_id, purpose, email, expires_at) \
         VALUES ($1, $2, 'verify', $3, now() + interval '24 hours')",
    )
    .bind(&hash[..])
    .bind(user_id)
    .bind(email)
    .execute(&state.db)
    .await?;
    let (subject, body) =
        mail::verify_email(&state.config.link(&format!("/verify-email?token={token}")));
    state.mailer.send(Mail {
        to: email.to_owned(),
        subject,
        body,
    });
    Ok(())
}

#[derive(Deserialize)]
struct TokenBody {
    token: String,
}

async fn verify_email(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<TokenBody>,
) -> ApiResult<StatusCode> {
    check(&state.limits.auth, &ip.0)?;
    let hash = crypto::sha256(body.token.trim().as_bytes());
    let mut tx = state.db.begin().await?;
    let row: Option<(Uuid, String)> = sqlx::query_as(
        "UPDATE email_tokens SET used_at = now() WHERE token_hash = $1 AND purpose = 'verify' \
         AND used_at IS NULL AND expires_at > now() RETURNING user_id, email::text",
    )
    .bind(&hash[..])
    .fetch_optional(&mut *tx)
    .await?;
    let Some((user_id, email)) = row else {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is invalid or expired; ask for a new one",
        ));
    };
    // Only if the account still has that address.
    let changed = sqlx::query("UPDATE users SET email_verified_at = now(), updated_at = now() WHERE id = $1 AND email = $2")
        .bind(user_id)
        .bind(&email)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is for an address the account no longer uses",
        ));
    }
    tx.commit().await?;
    audit(&state, Some(user_id), Some(ip), "email.verified", json!({})).await;
    Ok(StatusCode::NO_CONTENT)
}

async fn resend_verification(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<StatusCode> {
    let Some(email) = &user.email else {
        return Err(ApiError::bad(
            "no_email",
            "add an email to your account first",
        ));
    };
    if user.email_verified_at.is_some() {
        return Err(ApiError::conflict(
            "already_verified",
            "this email is already confirmed",
        ));
    }
    send_verification(&state, user.id, email).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Forgot {
    email: String,
}

/// Always answers 204, so it cannot tell anyone whether an account exists.
async fn forgot_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<Forgot>,
) -> ApiResult<StatusCode> {
    check(&state.limits.auth, &ip.0)?;
    let Ok(email) = validate::email(&body.email) else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if check(&state.limits.email_sends, &email).is_err() {
        return Ok(StatusCode::NO_CONTENT);
    }
    let user: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM users WHERE email = $1 AND disabled_at IS NULL")
            .bind(&email)
            .fetch_optional(&state.db)
            .await?;
    if let Some(user_id) = user {
        let (token, hash) = crypto::token("");
        sqlx::query(
            "INSERT INTO email_tokens (token_hash, user_id, purpose, email, expires_at) \
             VALUES ($1, $2, 'reset', $3, now() + interval '1 hour')",
        )
        .bind(&hash[..])
        .bind(user_id)
        .bind(&email)
        .execute(&state.db)
        .await?;
        let (subject, body) =
            mail::reset_password(&state.config.link(&format!("/reset-password?token={token}")));
        state.mailer.send(Mail {
            to: email,
            subject,
            body,
        });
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

#[derive(Deserialize)]
struct Reset {
    token: String,
    password: Zeroizing<String>,
}

/// Sets a new password from an emailed link, ends every session, and confirms the email (the
/// link proved the person reads it).
async fn reset_password(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<Reset>,
) -> ApiResult<StatusCode> {
    check(&state.limits.auth, &ip.0)?;
    let hash = crypto::sha256(body.token.trim().as_bytes());
    let mut tx = state.db.begin().await?;
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "UPDATE email_tokens t SET used_at = now() FROM users u WHERE t.token_hash = $1 AND t.purpose = 'reset' \
         AND t.used_at IS NULL AND t.expires_at > now() AND u.id = t.user_id \
         RETURNING t.user_id, t.email::text, u.username::text",
    )
    .bind(&hash[..])
    .fetch_optional(&mut *tx)
    .await?;
    let Some((user_id, email, username)) = row else {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is invalid or expired; ask for a new one",
        ));
    };
    validate::password(&body.password, &username)?;
    let password_hash = crypto::hash_password(body.password).await?;
    sqlx::query(
        "UPDATE users SET password_hash = $2, updated_at = now(), \
         email_verified_at = CASE WHEN email = $3 THEN coalesce(email_verified_at, now()) ELSE email_verified_at END \
         WHERE id = $1",
    )
    .bind(user_id)
    .bind(&password_hash)
    .bind(&email)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE email_tokens SET used_at = now() WHERE user_id = $1 AND purpose = 'reset' AND used_at IS NULL")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    audit(&state, Some(user_id), Some(ip), "password.reset", json!({})).await;
    Ok(StatusCode::NO_CONTENT)
}
