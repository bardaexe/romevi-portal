// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! `portal-api [serve | migrate | grant-role <username> <role> | revoke-role <username> <role> |
//! set-plan <username> <plan>]`: the logging, then the command (`app::cli`).

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    logging();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    romevi_portal_api::app::cli::run(&args).await
}

/// `RUST_LOG` (default: info, with sqlx's warnings only); JSON lines with
/// `PORTAL_LOG_FORMAT=json`.
fn logging() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn,tower_http=info"));
    if std::env::var("PORTAL_LOG_FORMAT").as_deref() == Ok("json") {
        tracing_subscriber::fmt()
            .with_env_filter(filter)
            .json()
            .init();
    } else {
        tracing_subscriber::fmt().with_env_filter(filter).init();
    }
}
