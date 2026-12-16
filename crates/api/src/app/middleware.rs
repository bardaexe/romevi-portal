// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The middleware every request passes: the client's address and the general rate limit, the
//! docs' MCP server's own limit, and cross-site request protection.

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::identity::launcher_token;
use crate::platform::http::{ClientIp, client_ip, csrf as csrf_check};
use crate::platform::limits;
use crate::state::AppState;

/// Records the client's address and applies the per-address request limit.
pub async fn client_ip(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let ip = client_ip::resolve(&state.config, &request);
    if let Err(e) = limits::check(&state.limits.general, &ip) {
        return e.into_response();
    }
    request.extensions_mut().insert(ClientIp(ip));
    next.run(request).await
}

/// The docs' MCP server's own limit, by address, on top of the general one.
pub async fn mcp_limit(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let ip = client_ip::resolve(&state.config, &request);
    if let Err(e) = limits::check(&state.limits.mcp, &ip) {
        return e.into_response();
    }
    next.run(request).await
}

/// Paths whose callers authenticate with a header credential, not a cookie, so a page on another
/// site cannot forge their requests: game servers (license), release tooling (release token), the
/// OAuth token and revocation endpoints (a code is useless without the verifier only its client
/// holds; a token is its own credential), the game's telemetry (telemetry token), and the docs'
/// MCP server (reads no cookie, changes nothing).
const EXEMPT_PREFIXES: &[&str] = &["/api/v1/game/", "/api/v1/releases"];
const EXEMPT_PATHS: &[&str] = &[
    "/api/v1/oauth/token",
    "/api/v1/oauth/revoke",
    "/api/v1/telemetry/batches",
    "/mcp",
];
/// The launcher's paths, exempt when the request carries a launcher token.
const LAUNCHER_PREFIXES: &[&str] = &["/api/v1/launcher/", "/api/v1/bench"];

fn exempt(request: &Request) -> bool {
    let path = request.uri().path();
    let launcher = launcher_token::bearer(request.headers()).is_some()
        && LAUNCHER_PREFIXES.iter().any(|p| path.starts_with(p));
    launcher || EXEMPT_PREFIXES.iter().any(|p| path.starts_with(p)) || EXEMPT_PATHS.contains(&path)
}

/// Cross-site request forgery protection for the browser API (`platform::http::csrf`).
pub async fn csrf(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !csrf_check::safe(request.method())
        && !exempt(&request)
        && let Err(e) = csrf_check::check(&state.config.origin(), request.headers())
    {
        return e.into_response();
    }
    next.run(request).await
}
