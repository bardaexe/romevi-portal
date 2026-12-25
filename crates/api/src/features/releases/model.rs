// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the download and release endpoints read and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

/// One file of a release, as its manifest lists it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReleaseFile {
    /// Relative to the package's root, with `/`.
    pub path: String,
    /// 64 lower-case hex digits.
    pub sha256: String,
}

#[derive(Serialize)]
pub struct ManifestAnswer {
    /// The signed manifest, a compact JWS; null for a release that was not signed.
    pub manifest: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Release {
    id: Uuid,
    product: String,
    channel: String,
    platform: String,
    version: String,
    file_name: String,
    size: i64,
    sha256: String,
    notes: String,
    #[serde(with = "time::serde::rfc3339")]
    published_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct LatestQuery {
    /// Only this channel's releases; none: every channel the caller sees.
    pub channel: Option<String>,
}

#[derive(Deserialize)]
pub struct HistoryQuery {
    pub product: String,
    pub channel: String,
    pub platform: Option<String>,
}

#[derive(Serialize)]
pub struct Link {
    pub url: String,
}

/// The newest package of ROME VI as a mod, as it is registered.
#[derive(sqlx::FromRow)]
pub struct ModRelease {
    pub id: Uuid,
    pub storage_key: String,
    pub manifest: String,
}

/// What `romevi.dll` in a game is told of it.
#[derive(Serialize)]
pub struct ModFeed {
    /// The signed manifest, a compact JWS: all the DLL believes.
    pub manifest: String,
    /// A link to storage for ten minutes, or a path of this API.
    pub url: String,
}

/// The newest program of the anti-cheat, as it is registered.
#[derive(sqlx::FromRow)]
pub struct GuardRelease {
    pub version: String,
    pub file_name: String,
    pub storage_key: String,
    pub size: i64,
    pub sha256: String,
}

/// What the launcher is told of it.
#[derive(Serialize)]
pub struct GuardProgram {
    pub version: String,
    pub file_name: String,
    pub size: i64,
    /// 64 hex digits.
    pub sha256: String,
    /// A link to storage for ten minutes, or a path of this API.
    pub url: String,
}

#[derive(Deserialize)]
pub struct NewUpload {
    pub product: String,
    pub channel: String,
    #[serde(default = "any_platform")]
    pub platform: String,
    pub version: String,
    pub file_name: String,
}

#[derive(Serialize)]
pub struct UploadLink {
    pub storage_key: String,
    /// PUT the file here within the hour.
    pub url: String,
}

#[derive(Deserialize)]
pub struct NewRelease {
    pub product: String,
    pub channel: String,
    /// windows, linux, or any (the default) when one file fits every system.
    #[serde(default = "any_platform")]
    pub platform: String,
    pub version: String,
    pub file_name: String,
    pub storage_key: String,
    pub size: i64,
    pub sha256: String,
    #[serde(default)]
    pub notes: String,
    /// What it was built from (the release CI's commits), up to 200 of `A-Z a-z 0-9 . _ - + : @ /`.
    #[serde(default)]
    pub source: Option<String>,
}

fn any_platform() -> String {
    "any".into()
}

#[derive(Deserialize)]
pub struct BuildsQuery {
    pub product: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Build {
    channel: String,
    platform: String,
    version: String,
    source: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    published_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct EditRelease {
    pub notes: String,
}
