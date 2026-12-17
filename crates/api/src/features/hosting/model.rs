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
    /// Who the server lets in (`home`, `friends`, `everyone`); older servers leave it out
    /// (`everyone`).
    #[serde(default)]
    pub reach: Option<String>,
}

#[derive(Serialize)]
pub struct Lease {
    pub server_id: Uuid,
    pub lease_seconds: i64,
    pub heartbeat_seconds: i64,
    /// The most players the plan allows; the server should not accept more.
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
    /// Who the server lets in, as with the session; left out, it stays as it was.
    #[serde(default)]
    pub reach: Option<String>,
    /// The UDP port the server's router gives its socket outside, once it knows it (STUN);
    /// left out, it stays as it was.
    #[serde(default)]
    pub outside_port: Option<u16>,
}

#[derive(Deserialize)]
pub struct Release {
    pub instance_id: Uuid,
}
