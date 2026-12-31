// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the public list and pages answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Listing {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// The owner's nickname, and their id for their profile.
    pub owner: String,
    pub owner_id: Uuid,
    /// The country (ISO 3166-1 two-letter code), or empty.
    pub region: String,
    pub address: String,
    /// The port players connect to: the port the server's router shows outside when it is
    /// joined by punching through it.
    pub port: i32,
    /// Players punch through the server's router to join (`POST /launcher/punches`).
    pub punch: bool,
    /// The server is reached through a relay its owner hosts: `address` and `port` are the
    /// relay's. Players join it like any other.
    pub relayed: bool,
    /// Only players on the server's whitelist get in.
    pub whitelisted: bool,
    pub players: i32,
    pub max_players: i32,
    pub game_mode: String,
    pub version: String,
    /// The server key (64 hex) players connect with; null for older servers.
    pub key: Option<String>,
    pub upvotes: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub online_since: OffsetDateTime,
    /// The icon's tag; sent as `icon_url`. The list carries no other picture.
    #[serde(skip)]
    pub icon: Option<String>,
    #[sqlx(skip)]
    pub icon_url: Option<String>,
    /// The seconds until the row can change with time alone (`reachability::SETTLED_SECONDS`):
    /// how long the list's copy may live. Never sent.
    #[serde(skip)]
    pub settled_seconds: f64,
}

#[derive(Deserialize)]
pub struct ListQuery {
    pub q: Option<String>,
    pub tag: Option<String>,
    #[serde(default)]
    pub offset: usize,
    pub limit: Option<usize>,
}

#[derive(Serialize)]
pub struct Page<'a> {
    pub total: usize,
    pub servers: &'a [Listing],
}

/// A server's page: what its owner set in the portal, and how it is doing. Listed servers only,
/// online or not; online means players can reach it (as in the list).
#[derive(Serialize, sqlx::FromRow)]
pub struct ServerPage {
    pub id: Uuid,
    name: String,
    owner: String,
    owner_id: Uuid,
    description: String,
    tags: Vec<String>,
    region: String,
    details: serde_json::Value,
    upvotes: i32,
    online: bool,
    address: Option<String>,
    port: Option<i32>,
    /// While online: players punch through the server's router to join.
    punch: Option<bool>,
    whitelisted: bool,
    players: Option<i32>,
    max_players: Option<i32>,
    version: Option<String>,
    /// The server key (64 hex) players connect with, while online; null for older servers.
    key: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    online_since: Option<OffsetDateTime>,
    /// The most players at once in the last 24 hours.
    peak_24h: i32,
    #[serde(skip)]
    pub pictures: serde_json::Value,
    #[sqlx(skip)]
    pub icon_url: Option<String>,
    #[sqlx(skip)]
    pub banner_url: Option<String>,
}

#[derive(Serialize)]
pub struct Stats {
    pub servers: usize,
    pub players: i64,
}
