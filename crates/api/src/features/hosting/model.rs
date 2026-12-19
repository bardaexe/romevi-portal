// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game server sends and gets back.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
}

#[derive(Deserialize)]
pub struct Release {
    pub instance_id: Uuid,
}
