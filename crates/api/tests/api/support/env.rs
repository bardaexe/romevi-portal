// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

/// The docs every scenario's API answers from: read once, by `api`.
pub static DOCS: std::sync::OnceLock<Arc<romevi_portal_api::features::docs::Docs>> =
    std::sync::OnceLock::new();

pub struct Env {
    pub app: Router,
    pub state: AppState,
    pub mail: Arc<Mutex<Vec<Mail>>>,
}

pub async fn env(postgres: &PostgreSQL, name: &str) -> Env {
    env_with(postgres, name, None).await
}

pub async fn env_with(postgres: &PostgreSQL, name: &str, stream: Option<String>) -> Env {
    env_adjusted(postgres, name, stream, |_| {}).await
}

pub async fn env_adjusted(
    postgres: &PostgreSQL,
    name: &str,
    stream: Option<String>,
    adjust: impl FnOnce(&mut Config),
) -> Env {
    postgres.create_database(name).await.unwrap();
    let mut config = Config::for_tests(postgres.settings().url(name));
    adjust(&mut config);
    config.client_ip_header = Some("x-real-ip".into());
    config.stream = stream.map(
        |base_url| romevi_portal_api::platform::config::StreamConfig {
            api_key: "test-key".into(),
            api_secret: "test-secret".to_owned().into(),
            base_url,
        },
    );
    let db = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let mail = Arc::new(Mutex::new(Vec::new()));
    let state = AppState::with(config, db, Mailer::Memory(mail.clone()))
        .await
        .unwrap();
    if let Some(docs) = DOCS.get() {
        state.docs.set(docs.clone());
    }
    Env {
        app: romevi_portal_api::router(state.clone()),
        state,
        mail,
    }
}

/// Another API instance beside `env`'s: the same configuration and database (already migrated),
/// its own pool, caches and notification connection, as a second instance in production.
pub async fn second_instance(env: &Env) -> Env {
    let config = env.state.config.clone();
    let db = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    let mail = Arc::new(Mutex::new(Vec::new()));
    let state = AppState::with(config, db, Mailer::Memory(mail.clone()))
        .await
        .unwrap();
    if let Some(docs) = DOCS.get() {
        state.docs.set(docs.clone());
    }
    Env {
        app: romevi_portal_api::router(state.clone()),
        state,
        mail,
    }
}

/// Waits until a condition holds, asking again every [`POLL_EVERY`], at most [`POLL_TRIES`]
/// times; false if it never did.
pub async fn eventually<F, Fut>(mut condition: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    for _ in 0..POLL_TRIES {
        if condition().await {
            return true;
        }
        tokio::time::sleep(POLL_EVERY).await;
    }
    false
}

/// How long [`eventually`] waits between two looks.
pub const POLL_EVERY: std::time::Duration = std::time::Duration::from_millis(50);
/// How many times [`eventually`] looks: ten seconds in all.
pub const POLL_TRIES: u32 = 200;

/// The romevi-docs checkout the API's docs are read from in the tests: `PORTAL_DOCS_DIR`, else
/// the one beside romevi-portal.
pub fn docs_checkout() -> std::path::PathBuf {
    std::env::var_os("PORTAL_DOCS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../romevi-docs").into())
}

/// The checkout's catalog, for the catalog's expectations.
pub fn content_catalog() -> Value {
    let path = docs_checkout().join("content/catalog/catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error} (romevi-docs checked out?)", path.display()));
    serde_json::from_str(&text).unwrap()
}
