// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Local development without installing PostgreSQL or Docker:
//!
//! ```text
//! cargo run -p romevi-portal-api --example dev      # API on http://127.0.0.1:8080
//! cd web && npm run dev                   # portal on http://localhost:5173
//! ```
//!
//! Downloads PostgreSQL once, keeps its data in `target/dev-postgres`, stores uploads in
//! `target/dev-storage`, and logs emails (with their links) instead of sending them. The docs (MCP
//! server, catalog search) come from https://docs.romevi.net, or from a romevi-docs checkout
//! with `PORTAL_DOCS_DIR=../romevi-docs`.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;

use postgresql_embedded::{PostgreSQL, Settings};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(
            "info,sqlx=warn,tower_http=info,postgresql=warn",
        ))
        .init();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let settings = Settings {
        data_dir: root.join("dev-postgres"),
        password_file: root.join("dev-postgres.pass"),
        port: 54329,
        password: "dev".into(),
        temporary: false,
        timeout: Some(std::time::Duration::from_secs(300)),
        ..Default::default()
    };
    let mut postgres = PostgreSQL::new(settings);
    postgres.setup().await?;
    postgres.start().await?;
    if !postgres.database_exists("portal").await? {
        postgres.create_database("portal").await?;
    }
    let url = postgres.settings().url("portal");

    let mut config = romevi_portal_api::platform::config::Config::for_tests(url);
    config.public_url = "http://localhost:5173".parse()?;
    config.bind = "127.0.0.1:8080".parse()?;
    config.storage =
        romevi_portal_api::platform::config::StorageConfig::Local(root.join("dev-storage"));
    config.release_token = Some(zeroize::Zeroizing::new("dev-release-token".into()));
    config.database_max_connections = 10;
    if let Some(directory) = std::env::var_os("PORTAL_DOCS_DIR") {
        config.docs = romevi_portal_api::platform::config::DocsConfig::Dir(directory.into());
    }
    let result = romevi_portal_api::serve(config).await;
    postgres.stop().await?;
    result
}
