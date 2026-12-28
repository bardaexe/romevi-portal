// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What blocks and reports are sent as and read back as.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

/// Why a mod is blocked, as servers and players are told; a report gives the same ones.
pub const REASONS: &[&str] = &["harmful", "rights", "illegal", "other"];

/// A mod to block: by `sha256` or by `mod`, never both.
#[derive(Deserialize)]
pub struct NewBlock {
    pub sha256: Option<String>,
    #[serde(rename = "mod")]
    pub mod_key: Option<String>,
    pub name: String,
    pub why: String,
    /// For the staff.
    pub reason: String,
}

#[derive(Deserialize)]
pub struct Lift {
    pub reason: String,
}

#[derive(Deserialize)]
pub struct NewReport {
    pub name: String,
    #[serde(default)]
    pub sha256: Option<String>,
    #[serde(default, rename = "mod")]
    pub mod_key: Option<String>,
    #[serde(default)]
    pub server: String,
    pub reason: String,
    #[serde(default)]
    pub details: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Block {
    id: Uuid,
    sha256: Option<String>,
    #[serde(rename = "mod")]
    mod_key: Option<String>,
    name: String,
    why: String,
    reason: String,
    /// Usernames; null when the account is gone.
    created_by: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    lifted_by: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    lifted_at: Option<OffsetDateTime>,
    lift_reason: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Report {
    id: Uuid,
    name: String,
    sha256: Option<String>,
    #[serde(rename = "mod")]
    mod_key: Option<String>,
    server: String,
    reason: String,
    details: String,
    reporter: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    closed_at: Option<OffsetDateTime>,
}

/// One entry of the signed list.
#[derive(sqlx::FromRow)]
pub struct Blocked {
    pub sha256: Option<String>,
    pub mod_key: Option<String>,
    pub why: String,
}

#[derive(Deserialize)]
pub struct ReportsQuery {
    #[serde(default)]
    pub closed: bool,
}
