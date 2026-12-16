// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The ROME VI portal API. See `docs/api.md` for the endpoints and `docs/security.md` for the
//! design of sessions, license leases and asset protection.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod app;
pub mod features;
pub mod identity;
pub mod jobs;
pub mod platform;
pub mod routes;
pub mod state;

use std::time::Duration;

use axum::Router;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::middleware::{from_fn, from_fn_with_state};
use axum::routing::get;
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::sensitive_headers::SetSensitiveHeadersLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::app::middleware;
use crate::features::{
    accounts, hosted_assets, hosting, launcher, listing, oauth, profile_sharing, telemetry,
};
use crate::platform::error::ApiError;
use crate::platform::http::api_headers;
use crate::state::AppState;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// JSON bodies are small; asset uploads raise this on their own route.
const BODY_LIMIT: usize = 64 * 1024;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .nest("/auth", accounts::auth_routes())
        .nest("/oauth", oauth::routes())
        .nest(
            "/account",
            accounts::account_routes().merge(profile_sharing::account_routes()),
        )
        .nest("/servers", features::servers::routes())
        .nest("/assets", features::assets::routes())
        .nest("/game", game_routes())
        .nest("/launcher", launcher_routes())
        .nest("/bench", features::bench::routes())
        .nest(
            "/public",
            listing::routes().merge(accounts::public_routes()),
        )
        .nest("/catalog", features::docs::routes())
        .nest("/support", features::support::routes())
        .nest("/friends", features::friends::routes())
        .nest("/chat", features::chat::routes())
        .nest("/users", features::profiles::routes())
        .nest("/reports", features::reports::routes())
        .nest("/admin", features::admin::routes())
        .nest("/telemetry", telemetry::routes())
        .merge(features::plans::routes())
        .merge(features::releases::routes())
        .fallback(|| async { ApiError::NotFound });

    // The docs' MCP server: public, read-only, rate-limited on its own too.
    let mcp = Router::new()
        .route_service("/mcp", features::docs::mcp_service(state.docs.clone()))
        .layer(from_fn_with_state(state.clone(), middleware::mcp_limit));

    let request_id = header::HeaderName::from_static("x-request-id");
    Router::new()
        .nest("/api/v1", api)
        .merge(mcp)
        .route("/api/health", get(health))
        .route(
            "/.well-known/oauth-authorization-server",
            get(features::oauth::metadata),
        )
        .layer(from_fn_with_state(state.clone(), middleware::csrf))
        .layer(from_fn_with_state(state.clone(), middleware::client_ip))
        .layer(from_fn(api_headers))
        .layer(DefaultBodyLimit::max(BODY_LIMIT))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            Duration::from_secs(120),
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

/// `/game`: what a game server calls with its license key.
fn game_routes() -> Router<AppState> {
    hosting::routes()
        .merge(hosted_assets::routes())
        .merge(profile_sharing::game_routes())
}

/// `/launcher`: the launcher's own endpoints, and the features it reaches with its token.
fn launcher_routes() -> Router<AppState> {
    launcher::routes()
        .nest("/signins", accounts::launcher_signin_routes())
        .nest("/friends", features::friends::routes())
        .merge(telemetry::launcher_routes())
        .merge(profile_sharing::launcher_routes())
}

/// Serves the API on `config.bind` until Ctrl-C or SIGTERM, then drains.
pub async fn serve(config: platform::config::Config) -> anyhow::Result<()> {
    let bind = config.bind;
    let docs = config.docs.clone();
    let state = AppState::start(config).await?;
    // The docs the MCP server and the catalog search answer from: the first load is waited for
    // (briefly), then they are kept current in the background.
    features::docs::start(docs, state.docs.clone()).await;
    let app = router(state.clone());
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "portal API listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown())
    .await?;
    // What telemetry is still in memory goes to the bucket before the process ends.
    if let Some(telemetry) = &state.telemetry {
        match tokio::time::timeout(Duration::from_secs(20), telemetry.flush()).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) => tracing::warn!(error = %error, "the last telemetry flush failed"),
            Err(_) => tracing::warn!("the last telemetry flush took too long"),
        }
    }
    Ok(())
}

async fn shutdown() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut s) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            s.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
}

/// For the load balancer: up when the database answers.
async fn health(State(state): State<AppState>) -> StatusCode {
    match sqlx::query("SELECT 1").execute(&state.db).await {
        Ok(_) => StatusCode::NO_CONTENT,
        Err(_) => StatusCode::SERVICE_UNAVAILABLE,
    }
}
