// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Serving: the state and its background work, the docs, the listener, and a graceful end.

use std::time::Duration;

use crate::features::docs;
use crate::platform::config::Config;
use crate::state::AppState;

/// How long the last telemetry flush may take at shutdown.
const LAST_FLUSH_TIMEOUT: Duration = Duration::from_secs(20);

/// Serves the API on `config.bind` until Ctrl-C or SIGTERM, then drains.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let bind = config.bind;
    let docs_from = config.docs.clone();
    let state = AppState::start(config).await?;
    tokio::spawn(super::jobs::run(state.clone()));
    // The docs the MCP server and the catalog search answer from: the first load is waited for
    // (briefly), then they are kept current in the background.
    docs::start(docs_from, state.docs.clone()).await;
    let app = super::router(state.clone());
    let listener = tokio::net::TcpListener::bind(bind).await?;
    tracing::info!(%bind, "portal API listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown(state.clone()))
    .await?;
    flush_telemetry(&state).await;
    Ok(())
}

/// What telemetry is still in memory goes to the bucket before the process ends.
async fn flush_telemetry(state: &AppState) {
    let Some(telemetry) = &state.telemetry else {
        return;
    };
    match tokio::time::timeout(LAST_FLUSH_TIMEOUT, telemetry.flush()).await {
        Ok(Ok(_)) => {}
        Ok(Err(error)) => tracing::warn!(error = %error, "the last telemetry flush failed"),
        Err(_) => tracing::warn!("the last telemetry flush took too long"),
    }
}

/// Waits for the end, then ends what is held open: the listener waits for every answer.
async fn shutdown(state: AppState) {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let term = async {
        if let Ok(mut terminate) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            terminate.recv().await;
        }
    };
    #[cfg(not(unix))]
    let term = std::future::pending::<()>();
    tokio::select! { _ = ctrl_c => {}, _ = term => {} }
    tracing::info!("shutting down");
    state.closing.send_replace(true);
}
