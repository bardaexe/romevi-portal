// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The router: where each feature is mounted, and the layers every request passes.

use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::get;
use axum::{Json, Router};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::sensitive_headers::SetSensitiveHeadersLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use super::middleware;
use crate::features::{
    accounts, admin, assets, bench, chat, docs, friends, guard, hosted_assets, hosting, launcher,
    listing, mod_blocks, oauth, panel, profile_sharing, profiles, punches, quotas, releases,
    reports, servers, support, telemetry, whitelist,
};
use crate::platform::error::ApiError;
use crate::platform::http::{ClientIp, api_headers};
use crate::state::AppState;

/// JSON bodies are small; asset uploads raise this on their own route.
const BODY_LIMIT: usize = 64 * 1024;
/// How long one request may take before it is answered 408.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);

/// The whole API: `/api/v1/...`, the docs' MCP server at `/mcp`, the health check and the OAuth
/// metadata, behind the layers every request passes.
pub fn router(state: AppState) -> Router {
    let request_id = header::HeaderName::from_static("x-request-id");
    Router::new()
        .nest("/api/v1", api())
        .merge(mcp(&state))
        .route("/api/health", get(health))
        .route(
            "/.well-known/oauth-authorization-server",
            get(oauth::metadata),
        )
        .layer(from_fn_with_state(state.clone(), middleware::csrf))
        .layer(from_fn_with_state(state.clone(), middleware::client_ip))
        .layer(from_fn(api_headers))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(SetSensitiveHeadersLayer::new([
            header::AUTHORIZATION,
            header::COOKIE,
            header::SET_COOKIE,
        ]))
        .layer(PropagateRequestIdLayer::new(request_id.clone()))
        .layer(SetRequestIdLayer::new(request_id, MakeRequestUuid))
        .layer(CatchPanicLayer::new())
        .with_state(state)
}

/// `/api/v1`: each feature under its path.
fn api() -> Router<AppState> {
    Router::new()
        .nest("/auth", accounts::auth_routes())
        .nest("/oauth", oauth::routes())
        .nest("/account", account_routes())
        .nest(
            "/servers",
            servers::routes()
                .merge(panel::server_routes())
                .merge(whitelist::server_routes()),
        )
        .nest("/assets", assets::routes())
        .nest("/game", game_routes())
        .nest("/launcher", launcher_routes())
        .nest("/bench", bench::routes())
        .nest("/public", public_routes())
        .nest("/catalog", docs::routes())
        .nest("/support", support::routes())
        .nest("/friends", friends::routes())
        .nest("/chat", chat::routes())
        .nest("/users", profiles::routes())
        .nest("/reports", reports::routes())
        .nest("/mods", mod_blocks::routes())
        .nest(
            "/admin",
            admin::routes().nest("/guard", guard::admin_routes()),
        )
        .nest("/telemetry", telemetry::routes())
        .merge(quotas::routes())
        .merge(releases::routes())
        .merge(guard::release_routes())
        .fallback(|| async { ApiError::NotFound })
}

/// The docs' MCP server: public, read-only, rate-limited on its own too.
fn mcp(state: &AppState) -> Router<AppState> {
    Router::new()
        .route_service("/mcp", docs::mcp_service(state.docs.clone()))
        .layer(from_fn_with_state(state.clone(), middleware::mcp_limit))
}

/// `/account`: the signed-in account, and what it shares with game servers.
fn account_routes() -> Router<AppState> {
    accounts::account_routes()
        .merge(profile_sharing::account_routes())
        .merge(guard::account_routes())
}

/// `/public`: what anyone may read: the server list and pages, profile pictures, and the address
/// the API sees the caller at.
fn public_routes() -> Router<AppState> {
    listing::routes()
        .merge(accounts::public_routes())
        .route("/address", get(address))
}

/// `/game`: what a game server calls with its license key.
fn game_routes() -> Router<AppState> {
    hosting::routes()
        .merge(hosted_assets::routes())
        .merge(profile_sharing::game_routes())
        .merge(punches::game_routes())
        .nest("/guard", guard::game_routes())
        .nest("/panel", panel::game_routes())
        .nest("/whitelist", whitelist::game_routes())
}

/// `/launcher`: the launcher's own endpoints, and the features it reaches with its token.
fn launcher_routes() -> Router<AppState> {
    launcher::routes()
        .nest("/signins", accounts::launcher_signin_routes())
        .nest("/friends", friends::routes())
        .nest("/chat", chat::launcher_routes())
        .nest("/support", support::launcher_routes())
        .nest("/users", profiles::launcher_routes())
        .merge(reports::launcher_routes())
        .merge(mod_blocks::launcher_routes())
        .merge(telemetry::launcher_routes())
        .merge(profile_sharing::launcher_routes())
        .merge(punches::launcher_routes())
        .nest(
            "/guard",
            guard::launcher_routes().merge(releases::launcher_guard_routes()),
        )
}

/// The caller's own address as the limits by address count it: whether a proxy in front still
/// passes it on shows only from outside (docs/deploy.md).
async fn address(ClientIp(address): ClientIp) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "address": address }))
}

/// For the load balancer: up when the database answers.
async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
