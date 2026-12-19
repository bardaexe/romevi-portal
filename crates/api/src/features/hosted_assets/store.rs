// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reads of the assets assigned to a server.

use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::identity::role;

/// Hosted assets are for ROME VI developers for now: only assets whose owner holds the developer
/// role (or admin, which holds every role) are served. `$2` and `$3` are those roles.
const OWNER_IS_DEVELOPER: &str =
    "EXISTS (SELECT 1 FROM users u WHERE u.id = a.owner_id AND (u.roles && ARRAY[$2, $3]::text[]))";

#[derive(Serialize, sqlx::FromRow)]
pub struct AssignedAsset {
    asset_id: Uuid,
    name: String,
    version_id: Uuid,
    version: i32,
    size: i64,
    /// SHA-256 of the package (hex), to check it after download.
    sha256: String,
}

/// The newest live version of each asset assigned to the server, if its owner is a developer.
pub async fn assigned(db: &PgPool, server_id: Uuid) -> sqlx::Result<Vec<AssignedAsset>> {
    sqlx::query_as::<_, AssignedAsset>(&format!(
        "SELECT a.id AS asset_id, a.name, v.id AS version_id, v.version, v.size, encode(v.sha256, 'hex') AS sha256 \
         FROM asset_servers x JOIN assets a ON a.id = x.asset_id \
         JOIN LATERAL (SELECT * FROM asset_versions WHERE asset_id = a.id AND withdrawn_at IS NULL ORDER BY version DESC LIMIT 1) v ON true \
         WHERE x.server_id = $1 AND {OWNER_IS_DEVELOPER} ORDER BY a.name",
    ))
    .bind(server_id)
    .bind(role::DEVELOPER)
    .bind(role::ADMIN)
    .fetch_all(db)
    .await
}

/// Where the version's package is kept, if it is the newest version of an asset assigned to
/// this server and its owner is a developer (older versions are not served).
pub async fn assigned_version(
    db: &PgPool,
    server_id: Uuid,
    version_id: Uuid,
) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar::<_, String>(&format!(
        "SELECT v.storage_key FROM asset_versions v JOIN asset_servers x ON x.asset_id = v.asset_id \
         JOIN assets a ON a.id = v.asset_id \
         WHERE v.id = $1 AND x.server_id = $4 AND {OWNER_IS_DEVELOPER} \
         AND v.version = (SELECT max(version) FROM asset_versions WHERE asset_id = v.asset_id AND withdrawn_at IS NULL)",
    ))
    .bind(version_id)
    .bind(role::DEVELOPER)
    .bind(role::ADMIN)
    .bind(server_id)
    .fetch_optional(db)
    .await
}
