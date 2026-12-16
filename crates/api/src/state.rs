// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::features::accounts::NameFilter;
use crate::features::listing::ListCache;
use crate::platform::config::Config;
use crate::platform::limits::Limits;
use crate::platform::mail::Mailer;
use crate::platform::storage::Storage;

/// Everything a request can reach. Cheap to clone.
#[derive(Clone)]
pub struct AppState(Arc<Inner>);

pub struct Inner {
    pub db: PgPool,
    pub config: Config,
    pub names: Arc<NameFilter>,
    pub limits: Limits,
    pub storage: Storage,
    pub mailer: Mailer,
    pub server_list: ListCache,
    /// Slots for reachability probes (`crate::features::reachability`), shared by the loop and new sessions.
    pub probes: tokio::sync::Semaphore,
    /// The probe's QUIC client endpoints (protocol 17 servers), made on first use.
    pub quic: crate::features::reachability::Endpoints,
    /// The benchmark aggregate as served.
    pub bench: crate::features::bench::Cache,
    /// Signs server join tickets.
    pub signer: crate::platform::signing::Signer,
    /// Messages and live updates; None when Stream is not configured.
    pub chat: Option<crate::features::chat::Chat>,
    /// The documentation in use, for the MCP server and the catalog search.
    pub docs: crate::features::docs::Library,
    /// Player telemetry's buffer and bucket; None when it is not configured.
    pub telemetry: Option<crate::features::telemetry::Telemetry>,
}

impl Deref for AppState {
    type Target = Inner;

    fn deref(&self) -> &Inner {
        &self.0
    }
}

impl AppState {
    pub fn new(inner: Inner) -> Self {
        Self(Arc::new(inner))
    }

    /// Connects, migrates and starts the background work.
    pub async fn start(config: Config) -> anyhow::Result<Self> {
        let db = PgPoolOptions::new()
            .max_connections(config.database_max_connections)
            .acquire_timeout(Duration::from_secs(5))
            .connect(&config.database_url)
            .await?;
        crate::MIGRATOR.run(&db).await?;
        let mailer = match (&config.cloudflare_email, &config.smtp_url) {
            (Some((account, token)), _) => {
                Mailer::cloudflare(account, token, config.mail_from.clone())?
            }
            (None, Some(url)) => Mailer::smtp(url, config.mail_from.clone())?,
            (None, None) => Mailer::Log,
        };
        Self::with(config, db, mailer).await
    }

    /// Builds the state around an existing pool (tests pass their own mailer).
    pub async fn with(config: Config, db: PgPool, mailer: Mailer) -> anyhow::Result<Self> {
        let names = Arc::new(NameFilter::empty());
        names.reload(&db).await?;
        let signer = crate::platform::signing::Signer::load(&db).await?;
        let chat = config
            .stream
            .as_ref()
            .map(crate::features::chat::Chat::new)
            .transpose()?;
        if let Some(chat) = chat.clone() {
            tokio::spawn(async move {
                if let Err(error) = chat.setup().await {
                    tracing::error!(error = ?error, "could not set up Stream; messages may not work");
                }
            });
        }
        let telemetry = config
            .telemetry
            .as_ref()
            .map(|t| crate::features::telemetry::Telemetry::new(t, db.clone()))
            .transpose()?;
        if let Some(telemetry) = telemetry.clone() {
            tokio::spawn(telemetry.run());
        }
        let state = Self::new(Inner {
            telemetry,
            chat,
            signer,
            storage: Storage::new(&config.storage)?,
            names: names.clone(),
            limits: Limits::new(),
            mailer,
            server_list: ListCache::default(),
            probes: tokio::sync::Semaphore::new(crate::features::reachability::IN_FLIGHT),
            quic: Default::default(),
            bench: Default::default(),
            docs: Default::default(),
            config,
            db: db.clone(),
        });
        tokio::spawn(crate::features::accounts::follow(names, db));
        tokio::spawn(crate::jobs::run(state.clone()));
        tokio::spawn(crate::features::reachability::run(state.clone()));
        Ok(state)
    }
}
