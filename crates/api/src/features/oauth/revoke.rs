// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Revocation (RFC 7009).

use axum::Form;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;

use super::store;
use super::token::OAuthError;
use crate::platform::crypto;
use crate::platform::http::ClientIp;
use crate::platform::limits::check_address;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct RevokeForm {
    token: Option<String>,
}

/// Either token ends the whole grant. The answer is 200 whether or not the token was live, so it
/// tells nothing about tokens.
pub async fn revoke(
    State(state): State<AppState>,
    ip: ClientIp,
    Form(form): Form<RevokeForm>,
) -> Result<StatusCode, OAuthError> {
    check_address(&state.limits.oauth, ip.0)?;
    let Some(token) = form
        .token
        .filter(|token| token.len() <= super::clients::TOKEN_MAX)
    else {
        return Err(OAuthError::new("invalid_request", "token is required"));
    };
    store::revoke(&state.db, &crypto::sha256(token.as_bytes())).await?;
    Ok(StatusCode::OK)
}
