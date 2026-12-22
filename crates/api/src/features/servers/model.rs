// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the owner's server endpoints read and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::page::Detail;
use crate::features::listing::Kind;

#[derive(Serialize, sqlx::FromRow)]
pub struct Server {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// A country's ISO 3166-1 two-letter code, or empty.
    pub region: String,
    pub details: serde_json::Value,
    #[serde(skip)]
    pub icon: Option<String>,
    #[serde(skip)]
    pub banner: Option<String>,
    /// Where the website loads the logo and banner from.
    #[sqlx(default)]
    pub icon_url: Option<String>,
    #[sqlx(default)]
    pub banner_url: Option<String>,
    pub listed: bool,
    /// A server of the project's own tests: never listed, joined by developers only. Chosen when
    /// the server was made.
    pub project_test: bool,
    pub license_prefix: String,
    #[serde(with = "time::serde::rfc3339")]
    pub license_rotated_at: OffsetDateTime,
    pub upvotes: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub online: bool,
    /// Online through the owner's relay: `address` and `port` are the relay's, and null until
    /// the server names one that is up.
    pub relayed: bool,
    pub address: Option<String>,
    pub port: Option<i32>,
    pub players: Option<i32>,
    pub max_players: Option<i32>,
    pub hostname: Option<String>,
    pub game_mode: Option<String>,
    pub version: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub heartbeat_at: Option<OffsetDateTime>,
    /// Online and reached by the portal from the internet in the last three minutes: in the
    /// public list (if listed). False while offline.
    pub reachable: bool,
    /// The portal's last successful probe of the running server (null while offline).
    #[serde(with = "time::serde::rfc3339::option")]
    pub reachable_at: Option<OffsetDateTime>,
    /// Why the last probe failed (`timed out`, `no answer on UDP`, `identity mismatch`,
    /// `refused`, `not a ROME VI server`, `private address`, `waiting for the relay`, ...), or
    /// null.
    pub probe_error: Option<String>,
    /// The running server's key (64 hex), as it reported it; null while offline and for older
    /// servers.
    pub key: Option<String>,
}

impl Server {
    pub fn with_urls(mut self) -> Self {
        self.icon_url = self.icon.as_deref().map(|tag| Kind::Icon.url(self.id, tag));
        self.banner_url = self
            .banner
            .as_deref()
            .map(|tag| Kind::Banner.url(self.id, tag));
        self
    }
}

#[derive(Deserialize)]
pub struct NewServer {
    pub name: String,
    #[serde(default = "yes")]
    pub listed: bool,
    /// Developers only. A test server is never listed, whatever `listed` says.
    #[serde(default)]
    pub project_test: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize)]
pub struct WithLicense {
    pub server: Server,
    /// Shown once: the portal cannot show it again.
    pub license_key: String,
}

#[derive(Deserialize)]
pub struct ServerPatch {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub region: Option<String>,
    pub details: Option<Vec<Detail>>,
    pub listed: Option<bool>,
    /// Never changed: named here only to refuse it.
    #[serde(default)]
    pub project_test: Option<serde_json::Value>,
}

/// A patch, checked: each field to set, or None to keep it.
pub struct Changes {
    pub name: Option<String>,
    pub description: Option<String>,
    pub tags: Option<Vec<String>>,
    pub region: Option<String>,
    pub details: Option<serde_json::Value>,
    pub listed: Option<bool>,
}
