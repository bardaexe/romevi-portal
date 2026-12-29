// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The middleware every request passes: the client's address and the general rate limit, the
//! docs' MCP server's own limit, and cross-site request protection with every feature's
//! exemptions.

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::features::{bench, docs, hosting, launcher, oauth, releases, telemetry};
use crate::identity::launcher_token;
use crate::platform::http::csrf::{self as csrf_check, Exempt};
use crate::platform::http::{ClientIp, client_ip};
use crate::platform::limits;
use crate::state::AppState;

/// Records the client's address and applies the per-address request limit.
pub async fn client_ip(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let ip = client_ip::resolve(&state.config, &request);
    if let Err(error) = limits::check_address(&state.limits.general, ip) {
        return error.into_response();
    }
    request.extensions_mut().insert(ClientIp(ip));
    next.run(request).await
}

/// The docs' MCP server's own limit, by address, on top of the general one.
pub async fn mcp_limit(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let ip = client_ip::resolve(&state.config, &request);
    if let Err(error) = limits::check_address(&state.limits.mcp, ip) {
        return error.into_response();
    }
    next.run(request).await
}

/// The paths whose callers carry their own credential rather than a cookie, as each feature
/// declares them (`CSRF_EXEMPT`).
const EXEMPT: &[&[Exempt]] = &[
    hosting::CSRF_EXEMPT,
    releases::CSRF_EXEMPT,
    oauth::CSRF_EXEMPT,
    telemetry::CSRF_EXEMPT,
    docs::CSRF_EXEMPT,
    launcher::CSRF_EXEMPT,
    bench::CSRF_EXEMPT,
];

fn exempt(request: &Request) -> bool {
    let path = request.uri().path();
    let launcher = launcher_token::bearer(request.headers()).is_some();
    EXEMPT
        .iter()
        .copied()
        .flatten()
        .any(|exemption| exemption.covers(path, launcher))
}

/// Cross-site request forgery protection for the browser API (`platform::http::csrf`).
pub async fn csrf(State(state): State<AppState>, request: Request, next: Next) -> Response {
    if !csrf_check::safe(request.method())
        && !exempt(&request)
        && let Err(error) = csrf_check::check(&state.config.origin(), request.headers())
    {
        return error.into_response();
    }
    next.run(request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn post(path: &str, bearer: bool) -> Request {
        let mut builder = Request::post(path);
        if bearer {
            builder = builder.header("authorization", "Bearer romevi_at_x");
        }
        builder.body(axum::body::Body::empty()).unwrap()
    }

    #[test]
    fn the_exemptions_are_those_of_before() {
        for path in [
            "/api/v1/game/session",
            "/api/v1/releases",
            "/api/v1/releases/x",
            "/api/v1/oauth/token",
            "/api/v1/oauth/revoke",
            "/api/v1/telemetry/batches",
            "/mcp",
        ] {
            assert!(exempt(&post(path, false)), "{path}");
        }
        for path in ["/api/v1/launcher/me", "/api/v1/bench/runs"] {
            assert!(exempt(&post(path, true)), "{path} with a launcher token");
            assert!(!exempt(&post(path, false)), "{path} without one");
        }
        for path in [
            "/api/v1/auth/login",
            "/api/v1/oauth/authorize",
            "/api/v1/telemetry/token",
            "/api/v1/mcp",
            "/api/v1/account",
        ] {
            assert!(!exempt(&post(path, true)), "{path}");
        }
    }
}
