// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Signing up: the account, the name check as people type, and confirming the email.

use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::json;
use uuid::Uuid;

use super::model::{Availability, AvailabilityQuery, Me, Register, TokenBody};
use super::store::{self, NewUser, Purpose};
use crate::identity::{Auth, audit, session, terms, user};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::mail::{self, Mail};
use crate::platform::validate;
use crate::state::AppState;

pub async fn register(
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
    terms::check_version(body.terms)?;
    let id = create(&state, body).await?;
    audit(
        &state,
        Some(id),
        Some(ip),
        "account.created",
        json!({ "method": "password", "terms": terms::TERMS_VERSION }),
    )
    .await;
    let cookie = session::start(&state, id, ip, &headers).await?;
    let user = user::by_id(&state.db, id).await?;
    let answer = (StatusCode::CREATED, Json(Me { user: Some(user) }));
    Ok(session::with_cookie(answer.into_response(), cookie))
}

/// Checks the form, keeps the account and sends the confirmation email; the new account's id.
async fn create(state: &AppState, body: Register) -> ApiResult<Uuid> {
    let username = validate::username(&body.username)?;
    let email = validate::email(&body.email)?;
    let nickname = validate::nickname(&body.nickname)?;
    validate::password(&body.password, &username)?;
    let password_hash = crypto::hash_password(body.password).await?;
    let id = Uuid::now_v7();
    let new = NewUser {
        id,
        username: &username,
        email: &email,
        nickname: &nickname,
        password_hash: &password_hash,
    };
    store::insert_user(&state.db, new).await?;
    state.names.add(Some(&username), Some(&email));
    send_verification(state, id, &email).await?;
    Ok(id)
}

/// Whether a username and an email are free. The bloom filters answer "free" on their own; a
/// "maybe taken" is confirmed in the database (a filter can be wrong that way, never the other).
pub async fn availability(
    State(state): State<AppState>,
    ip: ClientIp,
    Query(query): Query<AvailabilityQuery>,
) -> ApiResult<Json<Availability>> {
    check(&state.limits.availability, &ip.0)?;
    let mut result = Availability::default();
    if let Some(username) = query.username {
        let username = validate::username(&username)?;
        let maybe = state.names.may_have_username(&username);
        result.username = Some(!maybe || !store::username_exists(&state.db, &username).await?);
    }
    if let Some(address) = query.email {
        let address = validate::email(&address)?;
        let maybe = state.names.may_have_email(&address);
        result.email = Some(!maybe || !store::email_exists(&state.db, &address).await?);
    }
    Ok(Json(result))
}

/// Emails `email` a link that confirms it (24 hours, single use).
pub async fn send_verification(state: &AppState, user_id: Uuid, email: &str) -> ApiResult<()> {
    if check(&state.limits.email_sends, &email.to_owned()).is_err() {
        // Quietly skip: the person can ask again in a few minutes.
        return Ok(());
    }
    let (token, hash) = crypto::token("");
    store::insert_email_token(&state.db, &hash, user_id, Purpose::Verify, email).await?;
    let link = state.config.link(&format!("/verify-email?token={token}"));
    let (subject, body) = mail::verify_email(&link);
    state.mailer.send(Mail {
        to: email.to_owned(),
        subject,
        body,
    });
    Ok(())
}

pub async fn verify_email(
    State(state): State<AppState>,
    ip: ClientIp,
    Json(body): Json<TokenBody>,
) -> ApiResult<StatusCode> {
    check(&state.limits.auth, &ip.0)?;
    let hash = crypto::sha256(body.token.trim().as_bytes());
    let mut tx = state.db.begin().await?;
    let Some((user_id, email)) = store::take_verify_token(&mut tx, &hash).await? else {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is invalid or expired; ask for a new one",
        ));
    };
    // Only if the account still has that address.
    if !store::mark_verified(&mut tx, user_id, &email).await? {
        return Err(ApiError::bad(
            "invalid_token",
            "this link is for an address the account no longer uses",
        ));
    }
    tx.commit().await?;
    audit(&state, Some(user_id), Some(ip), "email.verified", json!({})).await;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn resend_verification(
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
