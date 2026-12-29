// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The token endpoint: a code for the first tokens, a refresh token for the next.

use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;
use uuid::Uuid;

use super::clients::{Client, TOKEN_MAX, VERIFIER_MAX, VERIFIER_MIN, client, url_safe};
use super::store::{self, IssuedCode, NewGrant};
use crate::identity::launcher_token::ACCESS_PREFIX;
use crate::identity::{audit, user};
use crate::platform::crypto;
use crate::platform::error::ApiError;
use crate::platform::http::ClientIp;
use crate::platform::limits::check_address;
use crate::state::AppState;

/// Refresh tokens start with this (access tokens with [`ACCESS_PREFIX`]), so a leaked one is
/// recognisable (and scannable).
pub const REFRESH_PREFIX: &str = "romevi_rt_";
pub const ACCESS_SECONDS: i64 = 3600;
/// A grant lapses after this long without its refresh token being used.
pub const GRANT_IDLE_DAYS: i64 = 90;
/// The most grants one account keeps per client (one per signed-in device); the oldest goes.
const MAX_GRANTS: i64 = 20;
/// The most characters kept of the name a client gives its computer.
const DEVICE_NAME_MAX: usize = 64;

/// An error as RFC 6749 §5.2 shapes it.
pub struct OAuthError {
    status: StatusCode,
    error: &'static str,
    description: &'static str,
}

impl OAuthError {
    pub fn new(error: &'static str, description: &'static str) -> Self {
        Self {
            status: StatusCode::BAD_REQUEST,
            error,
            description,
        }
    }

    fn grant(description: &'static str) -> Self {
        Self::new("invalid_grant", description)
    }
}

impl IntoResponse for OAuthError {
    fn into_response(self) -> Response {
        let mut response = (
            self.status,
            Json(json!({ "error": self.error, "error_description": self.description })),
        )
            .into_response();
        if self.status == StatusCode::UNAUTHORIZED {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static("Basic realm=\"romevi\""),
            );
        }
        response
    }
}

impl From<ApiError> for OAuthError {
    fn from(api_error: ApiError) -> Self {
        match api_error {
            ApiError::RateLimited => Self {
                status: StatusCode::TOO_MANY_REQUESTS,
                error: "slow_down",
                description: "too many requests; try again shortly",
            },
            other => {
                tracing::error!(error = ?other, "token request failed");
                Self {
                    status: StatusCode::INTERNAL_SERVER_ERROR,
                    error: "server_error",
                    description: "the portal could not answer; try again",
                }
            }
        }
    }
}

impl From<sqlx::Error> for OAuthError {
    fn from(error: sqlx::Error) -> Self {
        ApiError::from(error).into()
    }
}

#[derive(Deserialize)]
pub struct TokenForm {
    grant_type: Option<String>,
    client_id: Option<String>,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    /// An extension: what the client calls this computer, shown in the account's list
    /// ("ROME VI launcher on Windows"). Only on the first exchange.
    device: Option<String>,
}

#[derive(Serialize)]
pub struct TokenResponse {
    access_token: String,
    token_type: &'static str,
    expires_in: i64,
    refresh_token: String,
    scope: String,
}

fn no_store(access_token: String, refresh_token: String, scope: String) -> Response {
    let body = TokenResponse {
        access_token,
        token_type: "Bearer",
        expires_in: ACCESS_SECONDS,
        refresh_token,
        scope,
    };
    let mut response = Json(body).into_response();
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    response
}

pub async fn token(
    State(state): State<AppState>,
    ip: ClientIp,
    Form(form): Form<TokenForm>,
) -> Result<Response, OAuthError> {
    check_address(&state.limits.oauth, ip.0)?;
    let Some(client) = form.client_id.as_deref().and_then(client) else {
        return Err(OAuthError {
            status: StatusCode::UNAUTHORIZED,
            error: "invalid_client",
            description: "unknown client_id",
        });
    };
    match form.grant_type.as_deref() {
        Some("authorization_code") => exchange_code(&state, ip, client, form).await,
        Some("refresh_token") => refresh(&state, client, form).await,
        Some(_) => Err(OAuthError::new(
            "unsupported_grant_type",
            "use authorization_code or refresh_token",
        )),
        None => Err(OAuthError::new("invalid_request", "grant_type is required")),
    }
}

/// A new access token for a grant.
async fn access_token<'e>(
    db: impl sqlx::PgExecutor<'e>,
    grant: Uuid,
) -> Result<String, OAuthError> {
    let (token, hash) = crypto::token(ACCESS_PREFIX);
    store::insert_access_token(db, &hash, grant, ACCESS_SECONDS).await?;
    Ok(token)
}

fn expired() -> OAuthError {
    OAuthError::grant("this sign-in has expired; sign in again")
}

/// The code's grant, when the code is live, was issued to this client for this redirect URI,
/// and the verifier matches its challenge.
async fn redeem(
    state: &AppState,
    client: &Client,
    form: &TokenForm,
) -> Result<IssuedCode, OAuthError> {
    let (Some(code), Some(verifier), Some(redirect_uri)) = (
        form.code.as_deref(),
        form.code_verifier.as_deref(),
        form.redirect_uri.as_deref(),
    ) else {
        return Err(OAuthError::new(
            "invalid_request",
            "code, code_verifier and redirect_uri are required",
        ));
    };
    if code.len() > TOKEN_MAX || !url_safe(verifier, VERIFIER_MIN, VERIFIER_MAX, b".~") {
        return Err(expired());
    }
    let issued = store::take_code(&state.db, &crypto::sha256(code.as_bytes()))
        .await?
        .ok_or_else(expired)?;
    let expected = URL_SAFE_NO_PAD.encode(crypto::sha256(verifier.as_bytes()));
    if issued.client_id != client.id
        || issued.redirect_uri != redirect_uri
        || !bool::from(expected.as_bytes().ct_eq(issued.challenge.as_bytes()))
    {
        return Err(expired());
    }
    Ok(issued)
}

/// What the client calls this computer: at most 64 characters, no control characters.
fn device_name(device: Option<String>) -> Option<String> {
    device
        .map(|description| {
            description
                .chars()
                .filter(|character| !character.is_control())
                .take(DEVICE_NAME_MAX)
                .collect::<String>()
        })
        .filter(|description| !description.trim().is_empty())
}

async fn exchange_code(
    state: &AppState,
    ip: ClientIp,
    client: &'static Client,
    form: TokenForm,
) -> Result<Response, OAuthError> {
    let issued = redeem(state, client, &form).await?;
    let user = user::enabled(&state.db, issued.user_id)
        .await?
        .ok_or_else(expired)?;
    let device = device_name(form.device);
    let grant = Uuid::now_v7();
    let (refresh_token, refresh_hash) = crypto::token(REFRESH_PREFIX);
    let new = NewGrant {
        id: grant,
        user_id: user.id,
        client_id: client.id,
        scope: &issued.scope,
        device: device.as_deref(),
        refresh_hash: &refresh_hash,
        idle_days: GRANT_IDLE_DAYS,
    };
    let mut tx = state.db.begin().await?;
    store::insert_grant(&mut tx, new, MAX_GRANTS).await?;
    let access_token = access_token(&mut *tx, grant).await?;
    tx.commit().await?;
    let detail = json!({ "client": client.id, "scope": issued.scope, "device": device });
    audit(state, Some(user.id), Some(ip), "oauth.granted", detail).await;
    Ok(no_store(access_token, refresh_token, issued.scope))
}

async fn refresh(
    state: &AppState,
    client: &'static Client,
    form: TokenForm,
) -> Result<Response, OAuthError> {
    let Some(presented) = form.refresh_token.as_deref() else {
        return Err(OAuthError::new(
            "invalid_request",
            "refresh_token is required",
        ));
    };
    let signed_out = || OAuthError::grant("this sign-in has ended; sign in again");
    if !presented.starts_with(REFRESH_PREFIX) || presented.len() > TOKEN_MAX {
        return Err(signed_out());
    }
    let old = crypto::sha256(presented.as_bytes());
    let (new_token, new_hash) = crypto::token(REFRESH_PREFIX);
    let mut tx = state.db.begin().await?;
    let rotated =
        store::rotate_refresh(&mut tx, &old, &new_hash, client.id, GRANT_IDLE_DAYS).await?;
    let Some((grant, user_id, scope)) = rotated else {
        // A refresh token that was already used: someone else has a copy. End the grant.
        let ended = store::end_reused(&mut tx, &old).await?;
        tx.commit().await?;
        if let Some(user_id) = ended {
            let detail = json!({ "client": client.id });
            audit(
                state,
                Some(user_id),
                None,
                "oauth.reused_refresh_token",
                detail,
            )
            .await;
        }
        return Err(signed_out());
    };
    if user::enabled(&state.db, user_id).await?.is_none() {
        return Err(signed_out());
    }
    let access_token = access_token(&mut *tx, grant).await?;
    tx.commit().await?;
    Ok(no_store(access_token, new_token, scope))
}
