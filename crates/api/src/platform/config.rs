// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Configuration, from the environment only (see `deploy/.env.example`). Secrets never have a
//! default: a missing one disables its feature (email in development) or stops the start (the
//! database).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, bail};
use url::Url;
use zeroize::Zeroizing;

use super::release_key::ReleaseKey;

/// Hex digits in a Cloudflare account ID.
const CLOUDFLARE_ACCOUNT_ID_DIGITS: usize = 32;
/// Days a session lasts when `PORTAL_SESSION_DAYS` is not set.
const DEFAULT_SESSION_DAYS: u64 = 30;
/// The most days a session may last.
const MAX_SESSION_DAYS: u64 = 90;
/// Seconds in a day.
const SECONDS_PER_DAY: u64 = 86_400;
/// Database connections when `PORTAL_DATABASE_MAX_CONNECTIONS` is not set.
const DEFAULT_DATABASE_CONNECTIONS: u32 = 20;
/// The fewest characters in `PORTAL_PROXY_SECRET`.
const PROXY_SECRET_MIN: usize = 32;

#[derive(Clone)]
pub enum StorageConfig {
    /// Any S3-compatible store: Cloudflare R2, Backblaze B2, Wasabi, MinIO.
    S3 {
        endpoint: String,
        bucket: String,
        region: String,
        access_key_id: String,
        secret_access_key: Zeroizing<String>,
    },
    /// A local folder, for development and tests.
    Local(PathBuf),
    /// In memory, for tests.
    Memory,
}

/// Where player telemetry is stored (`crate::telemetry`). None: telemetry is off and its
/// endpoints answer `503 telemetry_disabled`.
#[derive(Clone)]
pub enum TelemetryConfig {
    /// An S3-compatible bucket (Cloudflare R2), from the four `TELEMETRY_S3_*` variables.
    S3 {
        endpoint: String,
        bucket: String,
        access_key_id: String,
        secret_access_key: Zeroizing<String>,
    },
    /// In memory, for tests.
    Memory,
}

/// Where the documentation the MCP server and the catalog search answer from comes from
/// (`features::docs::content`).
#[derive(Clone, Debug)]
pub enum DocsConfig {
    /// The docs site (`PORTAL_DOCS_URL`, `https://docs.romevi.net`): its `content/version.json`
    /// at the start and every five minutes, and the content file it names when it changes.
    Url(Url),
    /// A romevi-docs checkout (`PORTAL_DOCS_DIR`), read once at the start: for development.
    Dir(PathBuf),
}

/// The docs site the API reads its documentation from when nothing else is set.
pub const DOCS_URL: &str = "https://docs.romevi.net";

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: Zeroizing<String>,
    pub database_max_connections: u32,
    /// Where people reach the portal, without a trailing slash: links in emails, the OAuth
    /// issuer, and the only Origin a browser request may come from.
    pub public_url: Url,
    /// The header the reverse proxy puts the client's address in (`x-real-ip`,
    /// `cf-connecting-ip`). None: the socket's peer (no proxy).
    pub client_ip_header: Option<String>,
    /// Shared with the website's proxy (the Vercel Function that forwards `/api/*`): a request
    /// carrying it in `X-ROMEVI-Proxy` is believed about the visitor's address in
    /// `X-ROMEVI-Client-IP`. At least 32 characters.
    pub proxy_secret: Option<Zeroizing<String>>,
    pub session_lifetime: Duration,
    /// `smtps://user:password@host:465` or `smtp://...` (STARTTLS). None: emails are logged
    /// (development only; production refuses to start without it).
    pub smtp_url: Option<Zeroizing<String>>,
    /// Cloudflare Email Sending over HTTPS: the account ID and an API token with Email Sending
    /// Write. Used instead of SMTP when set (hosts such as Railway's lower plans block SMTP).
    pub cloudflare_email: Option<(String, Zeroizing<String>)>,
    pub mail_from: String,
    pub storage: StorageConfig,
    /// Player telemetry's bucket; None turns telemetry off.
    pub telemetry: Option<TelemetryConfig>,
    /// The API's own address, where the game sends telemetry straight (`PORTAL_API_URL`,
    /// `https://api.romevi.net`), so batches skip the website's proxy. None: the public URL.
    pub api_url: Option<Url>,
    /// Release tooling registers launcher builds and channel packages with this bearer token.
    pub release_token: Option<Zeroizing<String>>,
    /// Signs the releases' manifests (`PORTAL_RELEASE_SIGNING_KEY`). None: releases are
    /// registered without one.
    pub release_key: Option<ReleaseKey>,
    /// Stream Chat (`features::chat`). None: messages and live updates are off.
    pub stream: Option<StreamConfig>,
    /// The guard service (`features::guard`). None: this portal has no anti-cheat service.
    pub guard: Option<GuardConfig>,
    /// The website's `/privacy.json`: which privacy page is live and what it names
    /// (`features::guard`, `collecting`).
    pub privacy_file: String,
    /// Where the documentation comes from.
    pub docs: DocsConfig,
    pub production: bool,
}

/// A Stream Chat app: its key, its secret (signs the tokens) and where its API is.
#[derive(Clone)]
pub struct StreamConfig {
    pub api_key: String,
    pub api_secret: Zeroizing<String>,
    /// `https://chat.stream-io-api.com`, or a stand-in in tests.
    pub base_url: String,
}

/// The closed anti-cheat service, reached over a private network.
#[derive(Clone)]
pub struct GuardConfig {
    /// `http://guard-service.railway.internal:8080`, without a trailing slash.
    pub url: String,
    /// What the API proves itself with.
    pub credential: Zeroizing<String>,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn secret(name: &str) -> Option<Zeroizing<String>> {
    var(name).map(Zeroizing::new)
}

/// Telemetry's bucket from `TELEMETRY_S3_ENDPOINT`, `TELEMETRY_S3_BUCKET`,
/// `TELEMETRY_S3_ACCESS_KEY_ID` and `TELEMETRY_S3_SECRET_ACCESS_KEY`. Any missing turns telemetry
/// off (logged), and the API starts as usual.
fn telemetry_from_env() -> Option<TelemetryConfig> {
    let endpoint = var("TELEMETRY_S3_ENDPOINT");
    let bucket = var("TELEMETRY_S3_BUCKET");
    let access_key_id = var("TELEMETRY_S3_ACCESS_KEY_ID");
    let secret_access_key = secret("TELEMETRY_S3_SECRET_ACCESS_KEY");
    match (endpoint, bucket, access_key_id, secret_access_key) {
        (Some(endpoint), Some(bucket), Some(access_key_id), Some(secret_access_key)) => {
            Some(TelemetryConfig::S3 {
                endpoint: endpoint.trim_end_matches('/').to_owned(),
                bucket,
                access_key_id,
                secret_access_key,
            })
        }
        (None, None, None, None) => {
            tracing::info!("telemetry is off: the TELEMETRY_S3_* variables are not set");
            None
        }
        (email, bucket, account, secret) => {
            let missing: Vec<&str> = [
                ("TELEMETRY_S3_ENDPOINT", email.is_none()),
                ("TELEMETRY_S3_BUCKET", bucket.is_none()),
                ("TELEMETRY_S3_ACCESS_KEY_ID", account.is_none()),
                ("TELEMETRY_S3_SECRET_ACCESS_KEY", secret.is_none()),
            ]
            .into_iter()
            .filter(|(_, missing)| *missing)
            .map(|(name, _)| name)
            .collect();
            tracing::warn!(missing = ?missing, "telemetry is off: set all four TELEMETRY_S3_* variables");
            None
        }
    }
}

/// The guard service from `PORTAL_GUARD_URL` and `PORTAL_GUARD_CREDENTIAL`. Without the URL it is
/// off; a mistake turns it off too (logged) and never stops the API.
fn guard_from_env() -> Option<GuardConfig> {
    let url = var("PORTAL_GUARD_URL")?;
    if !url.parse::<Url>().is_ok_and(|url| url.has_host()) {
        tracing::error!("the guard service is off: PORTAL_GUARD_URL is not a URL");
        return None;
    }
    let Some(credential) = secret("PORTAL_GUARD_CREDENTIAL") else {
        tracing::error!("the guard service is off: PORTAL_GUARD_CREDENTIAL is not set");
        return None;
    };
    Some(GuardConfig {
        url: url.trim_end_matches('/').to_owned(),
        credential,
    })
}

/// `PORTAL_PUBLIC_URL`: required, and https in production.
fn public_url_from_env(production: bool) -> anyhow::Result<Url> {
    let public_url: Url = var("PORTAL_PUBLIC_URL")
        .context("PORTAL_PUBLIC_URL is required")?
        .trim_end_matches('/')
        .parse()
        .context("PORTAL_PUBLIC_URL is not a URL")?;
    if production && public_url.scheme() != "https" {
        bail!("PORTAL_PUBLIC_URL must be https in production");
    }
    Ok(public_url)
}

/// An S3 bucket (`PORTAL_S3_*`), required in production; else a folder.
fn storage_from_env(production: bool) -> anyhow::Result<StorageConfig> {
    Ok(match var("PORTAL_S3_BUCKET") {
        Some(bucket) => StorageConfig::S3 {
            endpoint: var("PORTAL_S3_ENDPOINT")
                .context("PORTAL_S3_ENDPOINT is required with a bucket")?,
            bucket,
            region: var("PORTAL_S3_REGION").unwrap_or_else(|| "auto".into()),
            access_key_id: var("PORTAL_S3_ACCESS_KEY_ID")
                .context("PORTAL_S3_ACCESS_KEY_ID is required")?,
            secret_access_key: secret("PORTAL_S3_SECRET_ACCESS_KEY")
                .context("PORTAL_S3_SECRET_ACCESS_KEY is required")?,
        },
        None if production => bail!("PORTAL_S3_BUCKET is required in production"),
        None => StorageConfig::Local(
            var("PORTAL_STORAGE_DIR")
                .unwrap_or_else(|| "./storage".into())
                .into(),
        ),
    })
}

/// Cloudflare's email service: both variables or neither.
fn cloudflare_email_from_env() -> anyhow::Result<Option<(String, Zeroizing<String>)>> {
    match (
        var("PORTAL_CLOUDFLARE_ACCOUNT_ID"),
        secret("PORTAL_CLOUDFLARE_EMAIL_TOKEN"),
    ) {
        (Some(account), Some(token)) => {
            if account.len() != CLOUDFLARE_ACCOUNT_ID_DIGITS
                || !account.bytes().all(|byte| byte.is_ascii_hexdigit())
            {
                bail!("PORTAL_CLOUDFLARE_ACCOUNT_ID must be the 32-character account ID");
            }
            Ok(Some((account, token)))
        }
        (None, None) => Ok(None),
        _ => bail!(
            "set both PORTAL_CLOUDFLARE_ACCOUNT_ID and PORTAL_CLOUDFLARE_EMAIL_TOKEN, or neither"
        ),
    }
}

/// A docs checkout (`PORTAL_DOCS_DIR`), else the docs site (`PORTAL_DOCS_URL`, else
/// [`DOCS_URL`]).
fn docs_from_env() -> anyhow::Result<DocsConfig> {
    Ok(match var("PORTAL_DOCS_DIR") {
        Some(directory) => DocsConfig::Dir(directory.into()),
        None => DocsConfig::Url(
            var("PORTAL_DOCS_URL")
                .as_deref()
                .unwrap_or(DOCS_URL)
                .trim_end_matches('/')
                .parse()
                .context("PORTAL_DOCS_URL is not a URL")?,
        ),
    })
}

/// Stream Chat: both the key and the secret, or neither.
fn stream_from_env() -> anyhow::Result<Option<StreamConfig>> {
    match (
        var("PORTAL_STREAM_API_KEY"),
        secret("PORTAL_STREAM_API_SECRET"),
    ) {
        (Some(api_key), Some(api_secret)) => Ok(Some(StreamConfig {
            api_key,
            api_secret,
            base_url: var("PORTAL_STREAM_BASE_URL")
                .unwrap_or_else(|| "https://chat.stream-io-api.com".into())
                .trim_end_matches('/')
                .to_owned(),
        })),
        (None, None) => Ok(None),
        _ => bail!("set both PORTAL_STREAM_API_KEY and PORTAL_STREAM_API_SECRET, or neither"),
    }
}

/// A number from the environment, or `default` when it is not set.
fn number_from_env<T: std::str::FromStr>(name: &str, default: T) -> anyhow::Result<T>
where
    T::Err: std::error::Error + Send + Sync + 'static,
{
    Ok(var(name)
        .map(|value| value.parse())
        .transpose()
        .context(name.to_owned())?
        .unwrap_or(default))
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let production = var("PORTAL_ENV").as_deref() != Some("development");
        let public_url = public_url_from_env(production)?;
        let privacy_file = format!("{}/privacy.json", public_url.as_str().trim_end_matches('/'));
        let storage = storage_from_env(production)?;
        let telemetry = telemetry_from_env();
        let api_url: Option<Url> = var("PORTAL_API_URL")
            .map(|value| value.trim_end_matches('/').parse())
            .transpose()
            .context("PORTAL_API_URL is not a URL")?;
        let smtp_url = secret("PORTAL_SMTP_URL");
        let cloudflare_email = cloudflare_email_from_env()?;
        if production && smtp_url.is_none() && cloudflare_email.is_none() {
            bail!(
                "PORTAL_SMTP_URL or PORTAL_CLOUDFLARE_ACCOUNT_ID with PORTAL_CLOUDFLARE_EMAIL_TOKEN is required in production"
            );
        }
        let docs = docs_from_env()?;
        let session_days: u64 = number_from_env("PORTAL_SESSION_DAYS", DEFAULT_SESSION_DAYS)?;
        Ok(Self {
            bind: var("PORTAL_BIND")
                .unwrap_or_else(|| "0.0.0.0:8080".into())
                .parse()
                .context("PORTAL_BIND")?,
            database_url: secret("PORTAL_DATABASE_URL")
                .context("PORTAL_DATABASE_URL is required")?,
            database_max_connections: number_from_env(
                "PORTAL_DATABASE_MAX_CONNECTIONS",
                DEFAULT_DATABASE_CONNECTIONS,
            )?,
            public_url,
            client_ip_header: var("PORTAL_CLIENT_IP_HEADER")
                .map(|header| header.to_ascii_lowercase()),
            proxy_secret: match secret("PORTAL_PROXY_SECRET") {
                Some(secret) if secret.len() < PROXY_SECRET_MIN => {
                    anyhow::bail!("PORTAL_PROXY_SECRET must be at least 32 characters")
                }
                other => other,
            },
            session_lifetime: Duration::from_secs(
                session_days.clamp(1, MAX_SESSION_DAYS) * SECONDS_PER_DAY,
            ),
            smtp_url,
            cloudflare_email,
            mail_from: var("PORTAL_MAIL_FROM")
                .unwrap_or_else(|| "ROME VI <no-reply@romevi.net>".into()),
            storage,
            telemetry,
            api_url,
            release_token: secret("PORTAL_RELEASE_TOKEN"),
            release_key: secret("PORTAL_RELEASE_SIGNING_KEY")
                .map(|key| ReleaseKey::from_hex(&key))
                .transpose()
                .context("PORTAL_RELEASE_SIGNING_KEY")?,
            stream: stream_from_env()?,
            guard: guard_from_env(),
            privacy_file,
            docs,
            production,
        })
    }

    /// The portal's own origin (`https://portal.romevi.net`), as browsers send it in `Origin`.
    pub fn origin(&self) -> String {
        self.public_url.origin().ascii_serialization()
    }

    pub fn link(&self, path: &str) -> String {
        format!("{}{}", self.public_url.as_str().trim_end_matches('/'), path)
    }

    /// A path on the API's own address (`api_url`, else the public URL).
    pub fn api_link(&self, path: &str) -> String {
        let base = self.api_url.as_ref().unwrap_or(&self.public_url);
        format!("{}{}", base.as_str().trim_end_matches('/'), path)
    }

    /// A configuration for tests.
    #[doc(hidden)]
    pub fn for_tests(database_url: String) -> Self {
        Self {
            bind: "127.0.0.1:0".parse().expect("address"),
            database_url: Zeroizing::new(database_url),
            database_max_connections: 5,
            public_url: "http://localhost:5173".parse().expect("url"),
            client_ip_header: None,
            proxy_secret: Some(Zeroizing::new(
                "proxy-secret-for-tests-0123456789abcdef".into(),
            )),
            session_lifetime: Duration::from_secs(SECONDS_PER_DAY),
            smtp_url: None,
            cloudflare_email: None,
            mail_from: "ROME VI <test@localhost>".into(),
            storage: StorageConfig::Memory,
            telemetry: Some(TelemetryConfig::Memory),
            api_url: None,
            release_token: Some(Zeroizing::new("release-token-for-tests".into())),
            release_key: None,
            stream: None,
            guard: None,
            privacy_file: String::new(),
            docs: DocsConfig::Url(DOCS_URL.parse().expect("url")),
            production: false,
        }
    }
}
