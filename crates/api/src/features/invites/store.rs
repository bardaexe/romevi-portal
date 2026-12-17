// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The invites SQL: codes, who used one, and punches.

use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::features::reachability::REACHED;

/// Housekeeping (`app::jobs`): codes a day after they end, grants and punches once they expire.
pub const CLEANUP: &[(&str, &str)] = &[
    (
        "server invites",
        "DELETE FROM server_invites WHERE coalesce(revoked_at, expires_at) < now() - interval '1 day'",
    ),
    (
        "invite grants",
        "DELETE FROM server_invite_grants WHERE expires_at < now()",
    ),
    (
        "server punches",
        "DELETE FROM server_punches WHERE expires_at < now()",
    ),
];

/// The server's reach as its live lease says (`everyone` for an older server); `None` when it
/// has no live lease.
pub async fn reach(db: &PgPool, server: Uuid) -> sqlx::Result<Option<String>> {
    sqlx::query_scalar(
        "SELECT coalesce(reach, 'everyone') FROM server_leases WHERE server_id = $1 AND expires_at > now()",
    )
    .bind(server)
    .fetch_optional(db)
    .await
}

/// Keeps a new code's hash, unless the server has `max_live` codes live already; when it ends.
pub async fn create(
    db: &PgPool,
    server: Uuid,
    hash: &[u8; 32],
    hours: i64,
    max_live: i64,
) -> sqlx::Result<Option<OffsetDateTime>> {
    sqlx::query_scalar(
        "INSERT INTO server_invites (id, server_id, code_hash, expires_at) \
         SELECT $1, $2, $3, now() + make_interval(hours => $4::int) \
         WHERE (SELECT count(*) FROM server_invites WHERE server_id = $2 AND revoked_at IS NULL AND expires_at > now()) < $5 \
         RETURNING expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(server)
    .bind(&hash[..])
    .bind(hours)
    .bind(max_live)
    .fetch_optional(db)
    .await
}

/// Ends every live code of the server; how many there were.
pub async fn revoke(db: &PgPool, server: Uuid) -> sqlx::Result<u64> {
    let done = sqlx::query(
        "UPDATE server_invites SET revoked_at = now() WHERE server_id = $1 AND revoked_at IS NULL AND expires_at > now()",
    )
    .bind(server)
    .execute(db)
    .await?;
    Ok(done.rows_affected())
}

/// What a good code leads to.
#[derive(sqlx::FromRow)]
pub struct Found {
    pub server_id: Uuid,
    pub name: String,
    pub address: String,
    pub port: i32,
    pub outside_port: Option<i32>,
    pub key: String,
    /// The portal's probe reached the server lately: no punch is needed.
    pub reached: bool,
    pub expires_at: OffsetDateTime,
}

/// The server a code leads to: the code is live, and its server runs (not `home`), with a key,
/// and its owner is not disabled.
pub async fn find(db: &PgPool, hash: &[u8; 32]) -> sqlx::Result<Option<Found>> {
    sqlx::query_as(&format!(
        "SELECT i.server_id, s.name, host(l.address) AS address, l.port, l.outside_port, \
             encode(l.transport_key, 'hex') AS key, coalesce({REACHED}, false) AS reached, i.expires_at \
         FROM server_invites i JOIN servers s ON s.id = i.server_id JOIN users u ON u.id = s.owner_id \
             JOIN server_leases l ON l.server_id = i.server_id \
         WHERE i.code_hash = $1 AND i.revoked_at IS NULL AND i.expires_at > now() AND l.expires_at > now() \
             AND coalesce(l.reach, 'everyone') <> 'home' AND l.transport_key IS NOT NULL AND u.disabled_at IS NULL"
    ))
    .bind(&hash[..])
    .fetch_optional(db)
    .await
}

/// Lets the player ask the server for punches for `seconds`.
pub async fn grant(db: &PgPool, user: Uuid, server: Uuid, seconds: i64) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO server_invite_grants (user_id, server_id, expires_at) VALUES ($1, $2, now() + make_interval(secs => $3)) \
         ON CONFLICT (user_id, server_id) DO UPDATE SET expires_at = EXCLUDED.expires_at",
    )
    .bind(user)
    .bind(server)
    .bind(seconds as f64)
    .execute(db)
    .await?;
    Ok(())
}

/// Whether the player used a code of the server lately, and the server runs and lets invited
/// players in.
pub async fn granted(db: &PgPool, user: Uuid, server: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM server_invite_grants g JOIN server_leases l ON l.server_id = g.server_id \
         WHERE g.user_id = $1 AND g.server_id = $2 AND g.expires_at > now() AND l.expires_at > now() \
             AND coalesce(l.reach, 'everyone') <> 'home')",
    )
    .bind(user)
    .bind(server)
    .fetch_one(db)
    .await
}

/// A punch for the server to serve, unless `max_waiting` wait already; its id.
pub async fn add_punch(
    db: &PgPool,
    (server, user): (Uuid, Uuid),
    (ip, port): (&str, i32),
    seconds: i64,
    max_waiting: i64,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO server_punches (id, server_id, user_id, address, port, expires_at) \
         SELECT $1, $2, $3, $4::inet, $5, now() + make_interval(secs => $6) \
         WHERE (SELECT count(*) FROM server_punches WHERE server_id = $2 AND served_at IS NULL AND expires_at > now()) < $7 \
         RETURNING id",
    )
    .bind(Uuid::now_v7())
    .bind(server)
    .bind(user)
    .bind(ip)
    .bind(port)
    .bind(seconds as f64)
    .bind(max_waiting)
    .fetch_optional(db)
    .await
}

/// Takes up to `most` of the server's waiting punches, oldest first, each once: id, ip, port.
pub async fn take_punches(
    db: &PgPool,
    server: Uuid,
    most: i64,
) -> sqlx::Result<Vec<(Uuid, String, i32)>> {
    sqlx::query_as(
        "UPDATE server_punches SET served_at = now() WHERE id IN ( \
             SELECT id FROM server_punches WHERE server_id = $1 AND served_at IS NULL AND expires_at > now() \
             ORDER BY created_at LIMIT $2 FOR UPDATE SKIP LOCKED) \
         RETURNING id, host(address), port",
    )
    .bind(server)
    .bind(most)
    .fetch_all(db)
    .await
}
