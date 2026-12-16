// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! What the asset endpoints read and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::package::FileEntry;

#[derive(Serialize, sqlx::FromRow)]
pub struct Asset {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
    pub latest_version: Option<i32>,
    pub server_ids: Vec<Uuid>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Version {
    id: Uuid,
    version: i32,
    /// The owner's name for it ("1.2.0"); None: shown as v<version>.
    label: Option<String>,
    notes: String,
    /// Withdrawn versions are not sent to servers.
    #[serde(with = "time::serde::rfc3339::option")]
    withdrawn_at: Option<OffsetDateTime>,
    size: i64,
    sha256: String,
    files: sqlx::types::Json<Vec<FileEntry>>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct AssetDetail {
    #[serde(flatten)]
    pub asset: Asset,
    pub versions: Vec<Version>,
}

#[derive(Deserialize)]
pub struct NewAsset {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Deserialize)]
pub struct AssetPatch {
    pub description: String,
}

#[derive(Serialize)]
pub struct Uploaded {
    pub version_id: Uuid,
    pub version: i32,
    pub files: Vec<FileEntry>,
}

#[derive(Deserialize)]
pub struct VersionChange {
    pub notes: Option<String>,
    /// true: servers stop getting this version and fall back to the newest one not withdrawn.
    pub withdrawn: Option<bool>,
}

#[derive(Deserialize)]
pub struct Assign {
    pub server_ids: Vec<Uuid>,
}
