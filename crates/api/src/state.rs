// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! `AppState`: everything a request can reach, built in one place.

use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tokio::sync::{Notify, Semaphore, watch};
use uuid::Uuid;

use crate::features::accounts::{self, NameFilter};
use crate::features::bench;
use crate::features::chat::{self, Chat};
use crate::features::docs::Library;
use crate::features::guard::{self, Guard};
use crate::features::hosting;
use crate::features::listing::{self, ListCache};
use crate::features::mod_blocks;
use crate::features::panel;
use crate::features::punches;
use crate::features::reachability::{self, Endpoints};
use crate::features::telemetry::Telemetry;
use crate::identity::{LicenseCache, license_cache, session};
use crate::platform::config::Config;
use crate::platform::limits::Limits;
use crate::platform::mail::Mailer;
use crate::platform::notices::Notices;
use crate::platform::recent::Recent;
use crate::platform::signing::Signer;
use crate::platform::storage::Storage;

/// How long a request waits for a free database connection.
const ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// The database's notifications on this instance (`platform::notices`): whether they
    /// arrive now, and how often the connection was made.
    pub notices: Arc<Notices>,
    /// Slots for reachability probes (`features::reachability`), shared by the loop and new
    /// sessions.
    pub probes: Semaphore,
    /// The probe's QUIC client endpoints (protocol 17 servers), made on first use.
    pub quic: Endpoints,
    /// The benchmark aggregate as served.
    pub bench: bench::Cache,
    /// The signed list of blocked server mods as served.
    pub mod_blocks: mod_blocks::Cache,
    /// Signs server join tickets.
    pub signer: Signer,
    /// Messages and live updates; None when Stream is not configured.
    pub chat: Option<Chat>,
    /// What happened in conversations lately, for the launchers that wait (`features::chat`).
    pub chat_live: chat::Live,
    /// True once the API shuts down: what is held open ends (`features::chat::listen`).
    pub closing: watch::Sender<bool>,
    /// The guard service's client; None when it is not configured.
    pub guard: Option<Guard>,
    /// The documentation in use, for the MCP server and the catalog search.
    pub docs: Library,
    /// Player telemetry's buffer and bucket; None when it is not configured.
    pub telemetry: Option<Telemetry>,
    /// The license keys looked up lately, by their hash (`identity::license_cache`).
    pub licenses: LicenseCache,
    /// Sessions whose use was recorded lately (`identity::session`).
    pub sessions_touched: Recent<Uuid>,
    /// The leases, by (server, instance), whose heartbeat reached this instance lately
    /// (`features::hosting`).
    pub leases_known: Recent<(Uuid, Uuid)>,
    /// Rung by every session and heartbeat: the probe loop, parked while no lease lives, wakes
    /// (`features::reachability`).
    pub leases_seen: Notify,
    /// The servers waiting on this instance for punches (`features::punches`).
    pub punch_waiters: punches::Waiters,
    /// The game servers linked to this instance for their panels, and the orders on their way
    /// (`features::panel`).
    pub panel: panel::Relay,
    /// The files downloaded in panels lately (`features::panel`).
    pub panel_downloads: panel::Downloads,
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

    /// Connects, migrates and builds the state. The housekeeping is started by `app::serve`.
    pub async fn start(config: Config) -> anyhow::Result<Self> {
        let db = connect(&config).await?;
        crate::MIGRATOR.run(&db).await?;
        let mailer = mailer(&config)?;
        Self::with(config, db, mailer).await
    }

    /// Builds the state around an existing pool (tests pass their own mailer) and starts the
    /// features' background work.
    pub async fn with(config: Config, db: PgPool, mailer: Mailer) -> anyhow::Result<Self> {
        let names = Arc::new(NameFilter::empty());
        names.reload(&db).await?;
        let state = Self::new(Inner {
            signer: Signer::load(&db).await?,
            chat: stream(&config)?,
            chat_live: Default::default(),
            closing: watch::Sender::new(false),
            guard: config.guard.as_ref().map(Guard::new).transpose()?,
            telemetry: telemetry(&config, &db)?,
            storage: Storage::new(&config.storage)?,
            names: names.clone(),
            limits: Limits::new(),
            mailer,
            server_list: ListCache::default(),
            notices: Arc::new(Notices::new()),
            probes: Semaphore::new(reachability::IN_FLIGHT),
            quic: Default::default(),
            bench: Default::default(),
            mod_blocks: Default::default(),
            docs: Default::default(),
            licenses: LicenseCache::default(),
            sessions_touched: session::touched(),
            leases_known: hosting::leases_known(),
            leases_seen: Notify::new(),
            punch_waiters: Default::default(),
            panel: Default::default(),
            panel_downloads: panel::downloads(),
            config,
            db,
        });
        state.start_background(names);
        Ok(state)
    }

    /// Stream's setup, the telemetry buffer, the notifications (the name filter's updates, the
    /// license keys, the server list, punches and chat events), the name filter's regular rebuild and the probe loop.
    fn start_background(&self, names: Arc<NameFilter>) {
        if let Some(chat) = self.chat.clone() {
            tokio::spawn(async move {
                if let Err(error) = chat.setup().await {
                    tracing::error!(error = ?error, "could not set up Stream; messages may not work");
                }
            });
        }
        if let Some(telemetry) = self.telemetry.clone() {
            tokio::spawn(telemetry.run());
        }
        if self.guard.is_some() {
            tokio::spawn(guard::follow(self.clone()));
        }
        let subscriptions = vec![
            accounts::subscription(names.clone(), self.db.clone()),
            license_cache::subscription(self.clone()),
            listing::subscription(self.clone()),
            punches::subscription(self.clone()),
            chat::subscription(self.clone()),
        ];
        tokio::spawn(self.notices.clone().run(self.db.clone(), subscriptions));
        tokio::spawn(accounts::rebuild_regularly(names, self.db.clone()));
        tokio::spawn(reachability::run(self.clone()));
    }
}

async fn connect(config: &Config) -> sqlx::Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(config.database_max_connections)
        .acquire_timeout(ACQUIRE_TIMEOUT)
        .connect(&config.database_url)
        .await
}

/// Cloudflare's email service when configured, else SMTP, else the log.
fn mailer(config: &Config) -> anyhow::Result<Mailer> {
    Ok(match (&config.cloudflare_email, &config.smtp_url) {
        (Some((account, token)), _) => {
            Mailer::cloudflare(account, token, config.mail_from.clone())?
        }
        (None, Some(url)) => Mailer::smtp(url, config.mail_from.clone())?,
        (None, None) => Mailer::Log,
    })
}

fn stream(config: &Config) -> anyhow::Result<Option<Chat>> {
    config.stream.as_ref().map(Chat::new).transpose()
}

fn telemetry(config: &Config, db: &PgPool) -> anyhow::Result<Option<Telemetry>> {
    config
        .telemetry
        .as_ref()
        .map(|config| Telemetry::new(config, db.clone()))
        .transpose()
}
