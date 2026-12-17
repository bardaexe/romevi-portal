// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What servers and launchers send about punches, and get back.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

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
pub struct AskPunch {
    pub server_id: Uuid,
    /// `ip:port`: where the player's game socket is seen outside, as STUN told it.
    pub address: String,
}

#[derive(Serialize)]
pub struct PunchAsked {
    pub punch_id: Uuid,
}
