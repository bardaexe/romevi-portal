// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The ROME VI portal API. See `docs/api.md` for the endpoints and `docs/security.md` for the
//! design of sessions, license leases and asset protection.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod avatar;
pub mod bench;
pub mod chat;
pub mod config;
pub mod crypto;
pub mod error;
pub mod http;
pub mod jobs;
pub mod limits;
pub mod mail;
pub mod mcp;
pub mod names;
pub mod package;
pub mod picture;
pub mod probe;
pub mod routes;
pub mod server_page;
pub mod session;
pub mod signing;
pub mod state;
pub mod storage;
pub mod telemetry;
pub mod validate;

use std::time::Duration;

use axum::extract::{DefaultBodyLimit, State};
use axum::http::{StatusCode, header};
use axum::routing::get;
use axum::{Router, middleware};
use tower_http::catch_panic::CatchPanicLayer;
use tower_http::compression::CompressionLayer;
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::sensitive_headers::SetSensitiveHeadersLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::error::ApiError;
use crate::routes::*;
use crate::state::AppState;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");

/// JSON bodies are small; asset uploads raise this on their own route.
const BODY_LIMIT: usize = 64 * 1024;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .nest("/auth", auth::routes())
        .nest("/oauth", oauth::routes())
        .nest("/account", account::routes())
        .nest("/servers", servers::routes())
        .nest("/assets", assets::routes())
        .nest("/game", game::routes())
        .nest("/launcher", launcher::routes())
        .nest("/bench", routes::bench::routes())
        .nest("/public", public::routes())
        .nest("/catalog", catalog::routes())
        .nest("/support", support::routes())
        .nest("/friends", friends::routes())
        .nest("/chat", messages::routes())
        .nest("/users", users::routes())
        .nest("/reports", reports::routes())
        .nest("/admin", admin::routes())
        .nest("/telemetry", routes::telemetry::routes())
        .merge(plans::routes())
        .merge(downloads::routes())
        .fallback(|| async { ApiError::NotFound });

    // The docs' MCP server: public, read-only, rate-limited on its own too.
    let mcp =
        Router::new()
            .route_service("/mcp", mcp::service())
            .layer(middleware::from_fn_with_state(
                state.clone(),
                http::mcp_limit,
            ));

    let request_id = header::HeaderName::from_static("x-request-id");
    Router::new()
        .nest("/api/v1", api)
        .merge(mcp)
        .route("/api/health", get(health))
        .route(
            "/.well-known/oauth-authorization-server",
            get(oauth::metadata),
        )
        .layer(middleware::from_fn_with_state(state.clone(), http::csrf))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            http::client_ip,
        ))
        .layer(middleware::from_fn(http::api_headers))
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

/// Serves the API on `config.bind` until Ctrl-C or SIGTERM, then drains.
pub async fn serve(config: config::Config) -> anyhow::Result<()> {
    let bind = config.bind;
    let docs = config.docs.clone();
    let state = AppState::start(config).await?;
    // The docs the MCP server and the catalog search answer from: the first load is waited for
    // (briefly), then they are kept current in the background.
    mcp::content::start(docs).await;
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
