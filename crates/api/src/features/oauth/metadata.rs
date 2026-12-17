// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the server publishes about itself: RFC 8414 metadata and the ticket-signing keys.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

use crate::identity::launcher_token::SCOPE_LAUNCHER;
use crate::state::AppState;

/// The keys server join tickets are signed with (RFC 7517; see `platform::signing`).
pub async fn jwks(State(state): State<AppState>) -> Response {
    let mut response = Json(state.signer.jwks()).into_response();
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    response
}

/// RFC 8414 server metadata, also served at `/.well-known/oauth-authorization-server`.
pub async fn metadata(State(state): State<AppState>) -> Json<serde_json::Value> {
    let config = &state.config;
    Json(json!({
        "issuer": config.link(""),
        "authorization_endpoint": config.link("/oauth/authorize"),
        "token_endpoint": config.link("/api/v1/oauth/token"),
        "revocation_endpoint": config.link("/api/v1/oauth/revoke"),
        "jwks_uri": config.link("/api/v1/oauth/jwks"),
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "revocation_endpoint_auth_methods_supported": ["none"],
        "scopes_supported": [SCOPE_LAUNCHER],
        "authorization_response_iss_parameter_supported": true,
    }))
}
