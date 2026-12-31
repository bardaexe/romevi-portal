// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game server sends and gets back.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::whitelist;

#[derive(Deserialize)]
pub struct StartSession {
    pub instance_id: Uuid,
    pub port: u16,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub game_mode: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub players: i32,
    #[serde(default)]
    pub max_players: i32,
    /// The server key (64 hex): SHA-256 of its certificate's SubjectPublicKeyInfo. Protocol 17
    /// servers must send it; older ones have none.
    #[serde(default)]
    pub key: Option<String>,
    /// The server is reached through a relay its owner hosts: the request's address is not
    /// stored, and the lease is listed at the relay a heartbeat names (`relay`).
    #[serde(default)]
    pub relayed: bool,
    /// What the server asks of the anti-cheat: `standard` or `strict`; anything else is `none`.
    /// While the guard service is down, nobody gets a ticket for a server that asks.
    #[serde(default)]
    pub guard: String,
    /// The server reports to another list, or to none: the public list leaves it out. Older
    /// servers say nothing and are listed.
    #[serde(default)]
    pub unlisted: bool,
    /// The server's server.toml keeps its whitelist from being changed here. Servers without
    /// whitelists say nothing.
    #[serde(default)]
    pub whitelist_locked: Option<bool>,
}

#[derive(Serialize)]
pub struct Lease {
    pub server_id: Uuid,
    pub lease_seconds: i64,
    pub heartbeat_seconds: i64,
    /// The slots the server reported, within the portal's bound; the server should not accept
    /// more.
    pub max_players: i32,
    /// The owner's account id (the `sub` of their join tickets): the server makes them admin.
    pub owner_id: Uuid,
    /// The lease is relayed (the session asked for it). A server that asked for a relay and
    /// gets no `relayed: true` back is talking to a portal without relays.
    pub relayed: bool,
    /// The server's whitelist, for it to see whether it has the newest; null when it has none.
    pub whitelist: Option<whitelist::Told>,
}

#[derive(Deserialize)]
pub struct Heartbeat {
    pub instance_id: Uuid,
    #[serde(default)]
    pub players: i32,
    #[serde(default)]
    pub max_players: i32,
    /// The portal accounts playing now; absent from older servers (presence is left alone).
    #[serde(default)]
    pub accounts: Option<Vec<String>>,
    /// The UDP port the server's router gives its socket outside, when players can punch
    /// through that router (two STUN servers saw it the same); left out, there is none.
    #[serde(default)]
    pub outside_port: Option<u16>,
    /// A relayed lease's relay: the `ip:port` players connect to. Left out, the server has no
    /// relay up, and it is not listed. Ignored on a lease that is not relayed.
    #[serde(default)]
    pub relay: Option<String>,
}

#[derive(Deserialize)]
pub struct Release {
    pub instance_id: Uuid,
}
