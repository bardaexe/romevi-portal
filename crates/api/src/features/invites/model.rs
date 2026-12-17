// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What servers and launchers send about invites and punches, and get back.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct CreateInvite {
    pub instance_id: Uuid,
    /// How long the code works, in hours (1 to 168); 24 when left out.
    #[serde(default)]
    pub hours: Option<i64>,
}

#[derive(Serialize)]
pub struct Invite {
    /// `XXXX-XXXX-XXXX`: shown once, never stored.
    pub code: String,
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct RevokeInvites {
    pub instance_id: Uuid,
}

#[derive(Serialize)]
pub struct Revoked {
    pub revoked: u64,
}

#[derive(Deserialize)]
pub struct Wait {
    /// Seconds to hold the request open when no punch is waiting (at most 25).
    #[serde(default)]
    pub wait: Option<u64>,
}

#[derive(Serialize)]
pub struct Punch {
    pub id: Uuid,
    /// `ip:port` (`[ip]:port` for IPv6): where the player's game is seen outside.
    pub address: String,
}

#[derive(Serialize)]
pub struct Punches {
    pub punches: Vec<Punch>,
}

#[derive(Deserialize)]
pub struct ResolveInvite {
    pub code: String,
}

#[derive(Serialize)]
pub struct Invited {
    pub server_id: Uuid,
    /// The server's name as its owner set it on the portal.
    pub name: String,
    /// The server's address and the port to connect to.
    pub address: String,
    pub port: u16,
    /// The server is not reached from outside without help: the game punches through its
    /// router first (`POST /launcher/punches`), asking `stun` where its own router puts it.
    pub punch: bool,
    /// The server key (64 hex): the launcher and the game connect with it pinned.
    pub key: String,
    pub stun: Vec<&'static str>,
    /// When the code stops working (the player may still join until then).
    #[serde(with = "time::serde::rfc3339")]
    pub expires_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct AskPunch {
    pub server_id: Uuid,
    /// `ip:port`: where the player's game socket is seen outside, as STUN told it.
    pub address: String,
}

#[derive(Serialize)]
pub struct PunchAsked {
    pub punch_id: Uuid,
}
