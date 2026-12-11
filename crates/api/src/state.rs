use std::ops::Deref;
use std::sync::Arc;
use std::time::Duration;

use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;

use crate::config::Config;
use crate::limits::Limits;
use crate::mail::Mailer;
use crate::names::NameFilter;
use crate::routes::public::ListCache;
use crate::storage::Storage;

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
    /// For OAuth providers. Short timeouts, no redirects followed.
    pub http: reqwest::Client,
    pub server_list: ListCache,
    /// The benchmark aggregate as served.
    pub bench: crate::routes::bench::Cache,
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
        let mailer = match &config.smtp_url {
            Some(url) => Mailer::smtp(url, config.mail_from.clone())?,
            None => Mailer::Log,
        };
        Self::with(config, db, mailer).await
    }

    /// Builds the state around an existing pool (tests pass their own mailer).
    pub async fn with(config: Config, db: PgPool, mailer: Mailer) -> anyhow::Result<Self> {
        let names = Arc::new(NameFilter::empty());
        names.reload(&db).await?;
        let state = Self::new(Inner {
            storage: Storage::new(&config.storage)?,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(10))
                .redirect(reqwest::redirect::Policy::none())
                .user_agent("ROMEVI-Portal/1")
                .build()?,
            names: names.clone(),
            limits: Limits::new(),
            mailer,
            server_list: ListCache::default(),
            bench: Default::default(),
            config,
            db: db.clone(),
        });
        tokio::spawn(crate::names::follow(names, db));
        tokio::spawn(crate::jobs::run(state.clone()));
        Ok(state)
    }
}
