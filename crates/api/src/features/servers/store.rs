// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The owner's servers' SQL.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Changes, Server};

/// The owner's servers with their leases. A relayed lease at the unspecified address
/// (`reachability::UNPLACED`, waiting for its relay) shows no address or port.
const SELECT: &str = "SELECT s.id, s.name, s.description, s.tags, s.region, s.details, \
    s.pictures -> 'icon' ->> 'tag' AS icon, s.pictures -> 'banner' ->> 'tag' AS banner, s.listed, s.project_test, s.license_prefix, s.license_rotated_at, \
    s.upvotes, s.created_at, coalesce(l.expires_at > now(), false) AS online, coalesce(l.expires_at > now() AND l.relayed, false) AS relayed, \
    CASE WHEN NOT (l.relayed AND l.address = '0.0.0.0'::inet) THEN host(l.address) END AS address, \
    CASE WHEN NOT (l.relayed AND l.address = '0.0.0.0'::inet) THEN l.port END AS port, \
    l.players, l.max_players, l.hostname, l.game_mode, l.version, l.started_at, l.heartbeat_at, \
    coalesce(l.expires_at > now() AND l.reachable_at > now() - interval '3 minutes', false) AS reachable, \
    CASE WHEN l.expires_at > now() THEN l.reachable_at END AS reachable_at, \
    CASE WHEN l.expires_at > now() THEN l.probe_error END AS probe_error, \
    CASE WHEN l.expires_at > now() THEN encode(l.transport_key, 'hex') END AS key \
    FROM servers s LEFT JOIN server_leases l ON l.server_id = s.id";

pub async fn owned(db: &PgPool, owner: Uuid) -> sqlx::Result<Vec<Server>> {
    sqlx::query_as::<_, Server>(&format!(
        "{SELECT} WHERE s.owner_id = $1 ORDER BY s.created_at"
    ))
    .bind(owner)
    .fetch_all(db)
    .await
}

pub async fn one(db: &PgPool, owner: Uuid, id: Uuid) -> sqlx::Result<Option<Server>> {
    sqlx::query_as::<_, Server>(&format!("{SELECT} WHERE s.id = $1 AND s.owner_id = $2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(db)
        .await
}

pub async fn count_owned(db: &mut PgConnection, owner: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM servers WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(db)
        .await
}

pub struct NewServer<'a> {
    pub id: Uuid,
    pub owner: Uuid,
    pub name: &'a str,
    pub listed: bool,
    pub project_test: bool,
    pub license_hash: &'a [u8],
    pub license_prefix: &'a str,
}

pub async fn insert(db: &mut PgConnection, server: NewServer<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO servers (id, owner_id, name, listed, license_hash, license_prefix, project_test) VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(server.id)
    .bind(server.owner)
    .bind(server.name)
    .bind(server.listed)
    .bind(server.license_hash)
    .bind(server.license_prefix)
    .bind(server.project_test)
    .execute(db)
    .await?;
    Ok(())
}

/// Applies the changes; whether the owner has that server.
pub async fn update(db: &PgPool, owner: Uuid, id: Uuid, changes: Changes) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE servers SET name = coalesce($3, name), description = coalesce($4, description), \
         tags = coalesce($5, tags), region = coalesce($6, region), details = coalesce($7, details), \
         listed = coalesce($8, listed) AND NOT project_test, updated_at = now() WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .bind(changes.name)
    .bind(changes.description)
    .bind(changes.tags)
    .bind(changes.region)
    .bind(changes.details)
    .bind(changes.listed)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// Whether the owner had that server.
pub async fn delete(db: &PgPool, owner: Uuid, id: Uuid) -> sqlx::Result<bool> {
    let gone = sqlx::query("DELETE FROM servers WHERE id = $1 AND owner_id = $2")
        .bind(id)
        .bind(owner)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}

/// A new license key, and the old one's lease ends; whether the owner has that server.
pub async fn rotate_license(
    db: &PgPool,
    owner: Uuid,
    id: Uuid,
    hash: &[u8],
    prefix: &str,
) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let changed = sqlx::query(
        "UPDATE servers SET license_hash = $3, license_prefix = $4, license_rotated_at = now(), updated_at = now() \
         WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(owner)
    .bind(hash)
    .bind(prefix)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Ok(false);
    }
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(true)
}

/// Sets a picture's tag. None: the owner has no such server; Some(old tag, if any).
pub async fn set_picture(
    db: &PgPool,
    owner: Uuid,
    id: Uuid,
    kind: &str,
    tag: &str,
) -> sqlx::Result<Option<Option<String>>> {
    sqlx::query_scalar(
        "WITH old AS (SELECT pictures -> $3 ->> 'tag' AS tag FROM servers WHERE id = $1 AND owner_id = $2 FOR UPDATE) \
         UPDATE servers SET pictures = pictures || jsonb_build_object($3::text, jsonb_build_object('tag', $4::text)), \
         updated_at = now() WHERE id = $1 AND owner_id = $2 RETURNING (SELECT tag FROM old)",
    )
    .bind(id)
    .bind(owner)
    .bind(kind)
    .bind(tag)
    .fetch_optional(db)
    .await
}

/// Removes a picture. None: the owner has no such server; Some(old tag, if any).
pub async fn remove_picture(
    db: &PgPool,
    owner: Uuid,
    id: Uuid,
    kind: &str,
) -> sqlx::Result<Option<Option<String>>> {
    sqlx::query_scalar(
        "WITH old AS (SELECT pictures -> $3 ->> 'tag' AS tag FROM servers WHERE id = $1 AND owner_id = $2 FOR UPDATE) \
         UPDATE servers SET pictures = pictures - $3::text, updated_at = now() WHERE id = $1 AND owner_id = $2 \
         RETURNING (SELECT tag FROM old)",
    )
    .bind(id)
    .bind(owner)
    .bind(kind)
    .fetch_optional(db)
    .await
}
