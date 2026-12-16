// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Request plumbing shared by every route: the client's address, the general rate limit,
//! cross-site request protection, response headers, cookies.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts, Request, State};
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::request::Parts;
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::error::{ApiError, ApiResult};
use crate::limits;
use crate::state::AppState;

/// The address the request came from: the socket's peer, or the reverse proxy's header when
/// one is configured (the API must then be reachable only through that proxy).
#[derive(Clone, Copy, Debug)]
pub struct ClientIp(pub IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<ClientIp>()
            .copied()
            .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("client address middleware missing")))
    }
}

/// The visitor's address as the website's proxy reports it, when the request proves it came
/// through that proxy (`Config::proxy_secret`).
fn proxied_ip(state: &AppState, headers: &HeaderMap) -> Option<IpAddr> {
    use subtle::ConstantTimeEq;
    let secret = state.config.proxy_secret.as_ref()?;
    let given = headers.get("x-romevi-proxy")?.as_bytes();
    if !bool::from(given.ct_eq(secret.as_bytes())) {
        return None;
    }
    headers
        .get("x-romevi-client-ip")?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn resolve_ip(state: &AppState, request: &Request) -> IpAddr {
    if let Some(ip) = proxied_ip(state, request.headers()) {
        return ip;
    }
    if let Some(name) = &state.config.client_ip_header
        && let Some(ip) = request
            .headers()
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.split(',').next())
            .and_then(|v| v.trim().parse::<IpAddr>().ok())
    {
        return ip;
    }
    request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip())
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

/// Records the client's address and applies the per-address request limit.
pub async fn client_ip(
    State(state): State<AppState>,
    mut request: Request,
    next: Next,
) -> Response {
    let ip = resolve_ip(&state, &request);
    if let Err(e) = limits::check(&state.limits.general, &ip) {
        return e.into_response();
    }
    request.extensions_mut().insert(ClientIp(ip));
    next.run(request).await
}

/// The docs' MCP server's own limit, by address, on top of the general one.
pub async fn mcp_limit(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let ip = resolve_ip(&state, &request);
    if let Err(e) = limits::check(&state.limits.mcp, &ip) {
        return e.into_response();
    }
    next.run(request).await
}

/// Cross-site request forgery protection for the browser API.
///
/// A state-changing request must carry `X-ROMEVI-CSRF: 1`. A page on another site cannot add a
/// custom header to a cross-origin request without a CORS preflight, which this API never
/// grants. When the browser says where the request came from (`Origin`, `Sec-Fetch-Site`),
/// that must be the portal too. Session cookies are `SameSite=Lax` on top of this.
///
/// Game servers, release tooling, the launcher and the game's telemetry authenticate with a
/// header credential, not a cookie, so they cannot be forged this way and are exempt. The OAuth token and revocation
/// endpoints use no cookie either: a code is useless without the verifier only its client holds,
/// and a token is its own credential. The docs' MCP server (`/mcp`) reads no cookie and changes
/// nothing: its POSTs are read-only questions.
pub async fn csrf(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let safe = matches!(
        *request.method(),
        Method::GET | Method::HEAD | Method::OPTIONS
    );
    let path = request.uri().path();
    let launcher = crate::routes::launcher::bearer(request.headers()).is_some()
        && (path.starts_with("/api/v1/launcher/") || path.starts_with("/api/v1/bench"));
    let exempt = path.starts_with("/api/v1/game/")
        || path.starts_with("/api/v1/releases")
        || path == "/api/v1/oauth/token"
        || path == "/api/v1/oauth/revoke"
        || path == "/api/v1/telemetry/batches"
        || path == "/mcp"
        || launcher;
    if !safe
        && !exempt
        && let Err(e) = check_csrf(&state, request.headers())
    {
        return e.into_response();
    }
    next.run(request).await
}

fn check_csrf(state: &AppState, headers: &HeaderMap) -> ApiResult<()> {
    let forbidden =
        ApiError::Forbidden("this request was refused: it did not come from the portal");
    if headers.get("x-romevi-csrf").and_then(|v| v.to_str().ok()) != Some("1") {
        return Err(forbidden);
    }
    if let Some(origin) = headers.get(header::ORIGIN)
        && origin.to_str().ok() != Some(state.config.origin().as_str())
    {
        return Err(forbidden);
    }
    if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok())
        && site != "same-origin"
        && site != "none"
    {
        return Err(forbidden);
    }
    Ok(())
}

/// Headers on every API response: nothing is cached unless a route says so, nothing is sniffed,
/// framed or allowed to run as a page. Only this site may embed a response, unless the route says
/// otherwise (public pictures, which the ROME VI launcher shows from its own origin); a route's
/// own Content-Security-Policy, stricter, is kept too.
pub async fn api_headers(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    let h = response.headers_mut();
    h.entry(header::CACHE_CONTROL)
        .or_insert(HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.entry(header::CONTENT_SECURITY_POLICY)
        .or_insert(HeaderValue::from_static(
            "default-src 'none'; frame-ancestors 'none'",
        ));
    h.entry("cross-origin-resource-policy")
        .or_insert(HeaderValue::from_static("same-origin"));
    response
}

pub fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v)
}

/// A `__Host-` cookie: sent only to this host, only over HTTPS, never readable by scripts.
pub fn set_cookie(name: &str, value: &str, max_age_secs: u64) -> HeaderValue {
    HeaderValue::from_str(&format!(
        "{name}={value}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age={max_age_secs}"
    ))
    .expect("cookie values are URL-safe")
}

pub fn clear_cookie(name: &str) -> HeaderValue {
    set_cookie(name, "", 0)
}

/// A 303 to a page of the portal.
pub fn redirect(state: &AppState, path: &str) -> Response {
    let mut response = StatusCode::SEE_OTHER.into_response();
    response.headers_mut().insert(
        header::LOCATION,
        HeaderValue::from_str(&state.config.link(path)).expect("a valid location"),
    );
    response
}

pub fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(|v| v.chars().take(256).collect())
}
