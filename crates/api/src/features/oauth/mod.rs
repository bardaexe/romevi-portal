// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The portal's own OAuth 2.0 authorization server. Other ROME VI programs (the launcher first)
//! sign in to an account through it; the portal itself signs in with nothing but passwords.
//!
//! Standards followed:
//! - RFC 6749: the authorization code grant, refresh tokens, and the error responses.
//! - RFC 7636: PKCE, required, S256 only.
//! - RFC 8252: native apps; a public client (no secret) receiving the code on a loopback address
//!   on any port it chose (`http://127.0.0.1:<port>/callback`).
//! - RFC 7009: revocation. RFC 8414: server metadata. RFC 9207: `iss` on the authorization
//!   response, so a client can tell the answer came from this server.
//! - OAuth 2.0 Security BCP (RFC 9700): refresh tokens rotate on every use, and a used one
//!   presented again ends the grant (it was copied).
//!
//! The flow:
//! 1. The client opens `/oauth/authorize?response_type=code&client_id=…&redirect_uri=…&
//!    code_challenge=…&code_challenge_method=S256&state=…&scope=…` in the browser. That page
//!    (the web app) checks the request with `GET /api/v1/oauth/authorize`, has the person sign
//!    in, and sends their answer with `POST /api/v1/oauth/authorize`.
//! 2. The browser goes to the client's `redirect_uri` with `code`, `state` and `iss`, or with
//!    `error=access_denied`.
//! 3. The client calls `POST /api/v1/oauth/token` (form-encoded) with the code and its verifier,
//!    and gets a one-hour access token and a refresh token.
//!
//! Access tokens are checked by `identity::launcher_token` and accepted only by the endpoints of
//! the scopes granted, never by the rest of the browser API: a stolen token cannot change a
//! password, an email or delete an account.

mod authorize;
mod clients;
mod metadata;
mod revoke;
mod store;
mod token;

use axum::Router;
use axum::routing::{get, post};

use crate::platform::http::csrf::Exempt;
use crate::state::AppState;

pub use metadata::metadata;

pub use store::CLEANUP;

/// A code is useless without the verifier only its client holds; a token is its own credential.
pub const CSRF_EXEMPT: &[Exempt] = &[
    Exempt::Path("/api/v1/oauth/token"),
    Exempt::Path("/api/v1/oauth/revoke"),
];

/// `/oauth`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/authorize",
            get(authorize::check_request).post(authorize::answer),
        )
        .route("/token", post(token::token))
        .route("/revoke", post(revoke::revoke))
        .route("/metadata", get(metadata::metadata))
        .route("/jwks", get(metadata::jwks))
}
