// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What reports are sent as and read back as.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

pub const PLAYER_REASONS: &[&str] = &[
    "cheating",
    "harassment",
    "hate",
    "scam",
    "name_or_picture",
    "other",
];
pub const SERVER_REASONS: &[&str] = &["inappropriate", "scam", "cheats", "impersonation", "other"];

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Player,
    Server,
}

impl Target {
    pub fn reasons(self) -> &'static [&'static str] {
        match self {
            Target::Player => PLAYER_REASONS,
            Target::Server => SERVER_REASONS,
        }
    }

    /// The `reports` column that names the target.
    pub fn column(self) -> &'static str {
        match self {
            Target::Player => "target_user",
            Target::Server => "target_server",
        }
    }
}

#[derive(Deserialize)]
pub struct NewReport {
    pub kind: Target,
    pub target: Uuid,
    pub reason: String,
    #[serde(default)]
    pub details: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct StaffReport {
    id: Uuid,
    reason: String,
    details: String,
    reporter: String,
    /// `player` or `server`.
    kind: String,
    target_id: Uuid,
    /// The player's username or the server's name.
    target_name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    closed_at: Option<OffsetDateTime>,
}

#[derive(Deserialize)]
pub struct StaffQuery {
    #[serde(default)]
    pub closed: bool,
}
