// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What blocks, reports and the sign-in are sent as and read back as.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::names::Kind;

/// What a report says is wrong.
pub const REASONS: &[&str] = &["harmful", "rights", "illegal", "other"];

#[derive(Deserialize)]
pub struct NewBlock {
    pub kind: Kind,
    /// A SHA-256, a page's address, `source:creator` or a source.
    pub value: String,
    pub name: String,
    /// What players and server owners are told.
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
    #[serde(default)]
    pub page: Option<String>,
    #[serde(default)]
    pub server: String,
    pub reason: String,
    #[serde(default)]
    pub details: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Block {
    id: Uuid,
    kind: String,
    value: String,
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
    page: Option<String>,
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
    /// [`Kind::name`].
    pub kind: String,
    pub value: String,
    pub name: String,
    pub why: String,
}

/// How players sign in at Vice Mods: the client id it gave ROME VI, and its two addresses. Nothing of
/// it is secret.
#[derive(Serialize, Deserialize, sqlx::FromRow)]
pub struct SignIn {
    pub client_id: String,
    pub authorize_url: String,
    pub token_url: String,
}

/// Whether servers and launchers may use Vice Mods as a source.
#[derive(Serialize, Deserialize)]
pub struct ViceModsSwitch {
    pub on: bool,
}

/// The list's one row.
#[derive(sqlx::FromRow)]
pub struct ListRow {
    pub serial: i64,
    pub vicemods_on: bool,
    client_id: Option<String>,
    authorize_url: Option<String>,
    token_url: Option<String>,
}

impl ListRow {
    pub fn sign_in(self) -> Option<SignIn> {
        Some(SignIn {
            client_id: self.client_id?,
            authorize_url: self.authorize_url?,
            token_url: self.token_url?,
        })
    }
}

#[derive(Deserialize)]
pub struct ReportsQuery {
    #[serde(default)]
    pub closed: bool,
}
