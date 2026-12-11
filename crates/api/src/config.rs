//! Configuration, from the environment only (see `deploy/.env.example`). Secrets never have a
//! default: a missing one disables its feature (an OAuth provider, email) or stops the start
//! (the database, the master key).

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::{bail, Context};
use url::Url;
use zeroize::Zeroizing;

#[derive(Clone)]
pub struct OAuthClient {
    pub id: String,
    pub secret: Zeroizing<String>,
}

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

#[derive(Clone)]
pub struct Config {
    pub bind: SocketAddr,
    pub database_url: Zeroizing<String>,
    pub database_max_connections: u32,
    /// Where people reach the portal, without a trailing slash: links in emails, OAuth redirect
    /// URLs, and the only Origin a browser request may come from.
    pub public_url: Url,
    /// The header the reverse proxy puts the client's address in (`x-real-ip`,
    /// `cf-connecting-ip`). None: the socket's peer (no proxy).
    pub client_ip_header: Option<String>,
    /// Wraps every asset's data key (32 bytes).
    pub master_key: Zeroizing<[u8; 32]>,
    pub session_lifetime: Duration,
    pub google: Option<OAuthClient>,
    pub discord: Option<OAuthClient>,
    /// Steam's sign-in needs no secret; the Web API key (optional) fetches the persona name.
    pub steam_enabled: bool,
    pub steam_api_key: Option<Zeroizing<String>>,
    /// `smtps://user:password@host:465` or `smtp://...` (STARTTLS). None: emails are logged
    /// (development only; production refuses to start without it).
    pub smtp_url: Option<Zeroizing<String>>,
    pub mail_from: String,
    pub storage: StorageConfig,
    /// Release tooling registers launcher builds and channel packages with this bearer token.
    pub release_token: Option<Zeroizing<String>>,
    pub production: bool,
}

fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().map(|v| v.trim().to_owned()).filter(|v| !v.is_empty())
}

fn secret(name: &str) -> Option<Zeroizing<String>> {
    var(name).map(Zeroizing::new)
}

pub fn oauth(prefix: &str) -> anyhow::Result<Option<OAuthClient>> {
    match (var(&format!("{prefix}_CLIENT_ID")), secret(&format!("{prefix}_CLIENT_SECRET"))) {
        (Some(id), Some(secret)) => Ok(Some(OAuthClient { id, secret })),
        (None, None) => Ok(None),
        _ => bail!("{prefix}_CLIENT_ID and {prefix}_CLIENT_SECRET must be set together"),
    }
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let production = var("PORTAL_ENV").as_deref() != Some("development");
        let public_url: Url = var("PORTAL_PUBLIC_URL")
            .context("PORTAL_PUBLIC_URL is required")?
            .trim_end_matches('/')
            .parse()
            .context("PORTAL_PUBLIC_URL is not a URL")?;
        if production && public_url.scheme() != "https" {
            bail!("PORTAL_PUBLIC_URL must be https in production");
        }
        let master_key = {
            let hex = secret("PORTAL_MASTER_KEY").context("PORTAL_MASTER_KEY is required")?;
            let bytes = hex::decode(hex.as_bytes()).context("PORTAL_MASTER_KEY is not hex")?;
            let key: [u8; 32] = bytes
                .try_into()
                .map_err(|_| anyhow::anyhow!("PORTAL_MASTER_KEY must be 64 hex digits"))?;
            Zeroizing::new(key)
        };
        let storage = match var("PORTAL_S3_BUCKET") {
            Some(bucket) => StorageConfig::S3 {
                endpoint: var("PORTAL_S3_ENDPOINT").context("PORTAL_S3_ENDPOINT is required with a bucket")?,
                bucket,
                region: var("PORTAL_S3_REGION").unwrap_or_else(|| "auto".into()),
                access_key_id: var("PORTAL_S3_ACCESS_KEY_ID").context("PORTAL_S3_ACCESS_KEY_ID is required")?,
                secret_access_key: secret("PORTAL_S3_SECRET_ACCESS_KEY")
                    .context("PORTAL_S3_SECRET_ACCESS_KEY is required")?,
            },
            None if production => bail!("PORTAL_S3_BUCKET is required in production"),
            None => StorageConfig::Local(
                var("PORTAL_STORAGE_DIR").unwrap_or_else(|| "./storage".into()).into(),
            ),
        };
        let smtp_url = secret("PORTAL_SMTP_URL");
        if production && smtp_url.is_none() {
            bail!("PORTAL_SMTP_URL is required in production");
        }
        let session_days: u64 = var("PORTAL_SESSION_DAYS")
            .map(|v| v.parse())
            .transpose()
            .context("PORTAL_SESSION_DAYS")?
            .unwrap_or(30);
        Ok(Self {
            bind: var("PORTAL_BIND")
                .unwrap_or_else(|| "0.0.0.0:8080".into())
                .parse()
                .context("PORTAL_BIND")?,
            database_url: secret("PORTAL_DATABASE_URL").context("PORTAL_DATABASE_URL is required")?,
            database_max_connections: var("PORTAL_DATABASE_MAX_CONNECTIONS")
                .map(|v| v.parse())
                .transpose()
                .context("PORTAL_DATABASE_MAX_CONNECTIONS")?
                .unwrap_or(20),
            public_url,
            client_ip_header: var("PORTAL_CLIENT_IP_HEADER").map(|h| h.to_ascii_lowercase()),
            master_key,
            session_lifetime: Duration::from_secs(session_days.clamp(1, 90) * 86_400),
            google: oauth("PORTAL_GOOGLE")?,
            discord: oauth("PORTAL_DISCORD")?,
            steam_enabled: var("PORTAL_STEAM_ENABLED").as_deref() == Some("true"),
            steam_api_key: secret("PORTAL_STEAM_API_KEY"),
            smtp_url,
            mail_from: var("PORTAL_MAIL_FROM").unwrap_or_else(|| "LeonidaMP <no-reply@localhost>".into()),
            storage,
            release_token: secret("PORTAL_RELEASE_TOKEN"),
            production,
        })
    }

    /// The portal's own origin (`https://portal.example.com`), as browsers send it in `Origin`.
    pub fn origin(&self) -> String {
        self.public_url.origin().ascii_serialization()
    }

    pub fn link(&self, path: &str) -> String {
        format!("{}{}", self.public_url.as_str().trim_end_matches('/'), path)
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
            master_key: Zeroizing::new([7; 32]),
            session_lifetime: Duration::from_secs(86_400),
            google: None,
            discord: None,
            steam_enabled: false,
            steam_api_key: None,
            smtp_url: None,
            mail_from: "LeonidaMP <test@localhost>".into(),
            storage: StorageConfig::Memory,
            release_token: Some(Zeroizing::new("release-token-for-tests".into())),
            production: false,
        }
    }
}
