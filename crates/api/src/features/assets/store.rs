// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The assets' SQL: assets, their versions, and the servers that may run them.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Asset, Version};
use super::package::FileEntry;
use crate::platform::error::{ApiError, ApiResult, is_unique};

const SELECT: &str = "SELECT a.id, a.name, a.description, a.created_at, a.updated_at, \
    (SELECT max(version) FROM asset_versions v WHERE v.asset_id = a.id AND v.withdrawn_at IS NULL) AS latest_version, \
    coalesce((SELECT array_agg(server_id ORDER BY server_id) FROM asset_servers x WHERE x.asset_id = a.id), '{}') AS server_ids \
    FROM assets a";

pub async fn owned(db: &PgPool, owner: Uuid) -> sqlx::Result<Vec<Asset>> {
    sqlx::query_as::<_, Asset>(&format!("{SELECT} WHERE a.owner_id = $1 ORDER BY a.name"))
        .bind(owner)
        .fetch_all(db)
        .await
}

pub async fn one(db: &PgPool, owner: Uuid, id: Uuid) -> sqlx::Result<Option<Asset>> {
    sqlx::query_as::<_, Asset>(&format!("{SELECT} WHERE a.id = $1 AND a.owner_id = $2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(db)
        .await
}

/// Every version, newest first.
pub async fn versions(db: &PgPool, asset: Uuid) -> sqlx::Result<Vec<Version>> {
    sqlx::query_as::<_, Version>(
        "SELECT id, version, label, notes, withdrawn_at, size, encode(sha256, 'hex') AS sha256, files, created_at FROM asset_versions \
         WHERE asset_id = $1 ORDER BY version DESC",
    )
    .bind(asset)
    .fetch_all(db)
    .await
}

pub async fn count_owned(db: &mut PgConnection, owner: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM assets WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(db)
        .await
}

/// 409 `name_taken` when the owner has an asset with that name.
pub async fn insert(
    db: &mut PgConnection,
    id: Uuid,
    owner: Uuid,
    name: &str,
    description: &str,
) -> ApiResult<()> {
    sqlx::query("INSERT INTO assets (id, owner_id, name, description) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(owner)
        .bind(name)
        .bind(description)
        .execute(db)
        .await
        .map_err(|error| {
            if is_unique(&error, "assets_owner_id_name_key") {
                ApiError::conflict("name_taken", "you already have an asset with that name")
            } else {
                error.into()
            }
        })?;
    Ok(())
}

/// Whether the owner has that asset.
pub async fn set_description(
    db: &PgPool,
    owner: Uuid,
    id: Uuid,
    description: &str,
) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE assets SET description = $3, updated_at = now() WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .bind(description)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// Where the asset's versions are stored.
pub async fn version_files(db: &PgPool, owner: Uuid, id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar(
        "SELECT v.storage_key FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.id = $1 AND a.owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .fetch_all(db)
    .await
}

/// Whether the owner had that asset.
pub async fn delete(db: &PgPool, owner: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let gone = sqlx::query("DELETE FROM assets WHERE id = $1 AND owner_id = $2")
        .bind(id)
        .bind(owner)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}

/// Locks the owner's asset until the transaction ends; whether they have it.
pub async fn lock(db: &mut PgConnection, owner: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let found: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM assets WHERE id = $1 AND owner_id = $2 FOR UPDATE")
            .bind(id)
            .bind(owner)
            .fetch_optional(db)
            .await?;
    Ok(found.is_some())
}

pub struct NewVersion<'a> {
    pub id: Uuid,
    pub asset: Uuid,
    pub label: Option<&'a str>,
    pub notes: &'a str,
    pub storage_key: &'a str,
    pub size: i64,
    pub sha256: &'a [u8],
    pub files: &'a [FileEntry],
}

/// Numbers the version after the last (the asset is locked), stores it and drops the versions
/// past `keep`; answers its number and the drop's storage keys. 409 `version_exists` when the
/// label is taken.
pub async fn insert_version(
    db: &mut PgConnection,
    new_version: NewVersion<'_>,
    keep: i32,
) -> ApiResult<(i32, Vec<String>)> {
    let version: i32 = sqlx::query_scalar(
        "SELECT coalesce(max(version), 0) + 1 FROM asset_versions WHERE asset_id = $1",
    )
    .bind(new_version.asset)
    .fetch_one(&mut *db)
    .await?;
    sqlx::query(
        "INSERT INTO asset_versions (id, asset_id, version, label, notes, storage_key, size, sha256, files) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(new_version.id)
    .bind(new_version.asset)
    .bind(version)
    .bind(new_version.label)
    .bind(new_version.notes)
    .bind(new_version.storage_key)
    .bind(new_version.size)
    .bind(new_version.sha256)
    .bind(sqlx::types::Json(new_version.files))
    .execute(&mut *db)
    .await
    .map_err(|error| {
        if is_unique(&error, "asset_versions_label") {
            ApiError::conflict("version_exists", "this asset already has a version with that name")
        } else {
            error.into()
        }
    })?;
    let old: Vec<String> = sqlx::query_scalar(
        "DELETE FROM asset_versions WHERE asset_id = $1 AND version <= $2 - $3 RETURNING storage_key",
    )
    .bind(new_version.asset)
    .bind(version)
    .bind(keep)
    .fetch_all(&mut *db)
    .await?;
    touch(db, new_version.asset).await?;
    Ok((version, old))
}

pub async fn touch(db: &mut PgConnection, asset: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE assets SET updated_at = now() WHERE id = $1")
        .bind(asset)
        .execute(db)
        .await?;
    Ok(())
}

/// Changes a version's notes or withdrawal; whether the owner has it.
pub async fn update_version(
    db: &PgPool,
    owner: Uuid,
    asset: Uuid,
    version: Uuid,
    notes: Option<&str>,
    withdrawn: Option<bool>,
) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE asset_versions v SET notes = coalesce($4, v.notes), \
         withdrawn_at = CASE WHEN $5::boolean IS NULL THEN v.withdrawn_at WHEN $5 THEN coalesce(v.withdrawn_at, now()) ELSE NULL END \
         FROM assets a WHERE v.id = $1 AND v.asset_id = $2 AND a.id = v.asset_id AND a.owner_id = $3",
    )
    .bind(version)
    .bind(asset)
    .bind(owner)
    .bind(notes)
    .bind(withdrawn)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// How many of these servers the owner has.
pub async fn count_servers_owned(
    db: &mut PgConnection,
    owner: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM servers WHERE owner_id = $1 AND id = ANY($2)")
        .bind(owner)
        .bind(ids)
        .fetch_one(db)
        .await
}

/// The servers that may run the asset, replaced.
pub async fn set_servers(db: &mut PgConnection, asset: Uuid, ids: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM asset_servers WHERE asset_id = $1")
        .bind(asset)
        .execute(&mut *db)
        .await?;
    sqlx::query("INSERT INTO asset_servers (asset_id, server_id) SELECT $1, unnest($2::uuid[])")
        .bind(asset)
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}
