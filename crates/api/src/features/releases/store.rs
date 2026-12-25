// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The releases' SQL.

use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Build, GuardRelease, ModRelease, NewRelease, Release};
use crate::platform::error::{ApiError, ApiResult, is_unique};

const SELECT: &str = "SELECT id, product, channel, platform, version, file_name, size, encode(sha256, 'hex') AS sha256, notes, published_at FROM releases";

/// Every read of `/downloads` has this: the anti-cheat's program is not among the downloads.
const LISTED: &str = "product <> 'guard'";

/// The newest release of each product on each channel and system, on these channels.
pub async fn latest(db: &PgPool, channels: &[&str]) -> sqlx::Result<Vec<Release>> {
    sqlx::query_as::<_, Release>(&format!(
        "SELECT DISTINCT ON (product, channel, platform) * FROM ({SELECT}) r WHERE channel = ANY($1) AND {LISTED} \
         ORDER BY product, channel, platform, published_at DESC"
    ))
    .bind(channels)
    .fetch_all(db)
    .await
}

/// The newest 50 releases of a product on a channel (on one system, when given).
pub async fn history(
    db: &PgPool,
    product: &str,
    channel: &str,
    platform: Option<&str>,
) -> sqlx::Result<Vec<Release>> {
    sqlx::query_as::<_, Release>(&format!(
        "{SELECT} WHERE {LISTED} AND product = $1 AND channel = $2 AND ($3::text IS NULL OR platform = $3) \
         ORDER BY published_at DESC LIMIT 50"
    ))
    .bind(product)
    .bind(channel)
    .bind(platform)
    .fetch_all(db)
    .await
}

/// A release's storage key and file name, when it is on one of these channels.
pub async fn file_of(
    db: &PgPool,
    id: Uuid,
    channels: &[&str],
) -> sqlx::Result<Option<(String, String)>> {
    sqlx::query_as::<_, (String, String)>(&format!(
        "SELECT storage_key, file_name FROM releases WHERE id = $1 AND channel = ANY($2) AND {LISTED}"
    ))
    .bind(id)
    .bind(channels)
    .fetch_optional(db)
    .await
}

/// A release's signed manifest, when it is on one of these channels; its own None is a release
/// that was not signed.
pub async fn manifest_of(
    db: &PgPool,
    id: Uuid,
    channels: &[&str],
) -> sqlx::Result<Option<Option<String>>> {
    sqlx::query_scalar(&format!(
        "SELECT manifest FROM releases WHERE id = $1 AND channel = ANY($2) AND {LISTED}"
    ))
    .bind(id)
    .bind(channels)
    .fetch_optional(db)
    .await
}

/// The newest program of the anti-cheat on the release channel.
pub async fn guard_program(db: &PgPool) -> sqlx::Result<Option<GuardRelease>> {
    sqlx::query_as(
        "SELECT version, file_name, storage_key, size, encode(sha256, 'hex') AS sha256 FROM releases \
         WHERE product = 'guard' AND channel = 'release' AND platform = 'windows' ORDER BY published_at DESC LIMIT 1",
    )
    .fetch_optional(db)
    .await
}

/// The newest package of ROME VI as a mod on the release channel.
pub async fn mod_release(db: &PgPool) -> sqlx::Result<Option<ModRelease>> {
    sqlx::query_as(
        "SELECT id, storage_key, manifest FROM releases \
         WHERE product = 'mod' AND channel = 'release' AND platform = 'windows' AND manifest IS NOT NULL \
         ORDER BY published_at DESC LIMIT 1",
    )
    .fetch_optional(db)
    .await
}

pub async fn one(db: &PgPool, id: Uuid) -> sqlx::Result<Release> {
    sqlx::query_as::<_, Release>(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_one(db)
        .await
}

/// Whether that version is registered on the channel for the system.
pub async fn registered(
    db: &PgPool,
    product: &str,
    channel: &str,
    platform: &str,
    version: &str,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM releases \
         WHERE product = $1 AND channel = $2 AND platform = $3 AND version = $4)",
    )
    .bind(product)
    .bind(channel)
    .bind(platform)
    .bind(version)
    .fetch_one(db)
    .await
}

/// 409 `release_exists` when that version is registered on the channel for the system.
pub async fn insert(
    db: &PgPool,
    id: Uuid,
    body: &NewRelease,
    sha256: &[u8],
    source: Option<&str>,
    manifest: Option<&str>,
) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO releases (id, product, channel, platform, version, file_name, storage_key, size, sha256, notes, source, manifest) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(id)
    .bind(&body.product)
    .bind(&body.channel)
    .bind(&body.platform)
    .bind(body.version.trim())
    .bind(body.file_name.trim())
    .bind(&body.storage_key)
    .bind(body.size)
    .bind(sha256)
    .bind(&body.notes)
    .bind(source)
    .bind(manifest)
    .execute(db)
    .await
    .map_err(|error| {
        if is_unique(&error, "releases_product_channel_platform_version_key") {
            ApiError::conflict("release_exists", "that version is already registered on this channel for this system")
        } else {
            error.into()
        }
    })?;
    Ok(())
}

/// Every release of a product, newest first.
pub async fn builds(db: &PgPool, product: &str) -> sqlx::Result<Vec<Build>> {
    sqlx::query_as::<_, Build>(
        "SELECT channel, platform, version, source, published_at FROM releases \
         WHERE product = $1 ORDER BY published_at DESC",
    )
    .bind(product)
    .fetch_all(db)
    .await
}

/// Whether the release exists.
pub async fn set_notes(db: &PgPool, id: Uuid, notes: &str) -> sqlx::Result<bool> {
    let changed = sqlx::query("UPDATE releases SET notes = $2 WHERE id = $1")
        .bind(id)
        .bind(notes)
        .execute(db)
        .await?
        .rows_affected();
    Ok(changed > 0)
}

/// Whether the release existed.
pub async fn delete(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    let gone = sqlx::query("DELETE FROM releases WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}
