// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The punches SQL.

use sqlx::PgPool;
use uuid::Uuid;

use crate::features::reachability::LISTED;

/// Housekeeping (`app::jobs`): punches once they expire.
pub const CLEANUP: &[(&str, &str)] = &[(
    "server punches",
    "DELETE FROM server_punches WHERE expires_at < now()",
)];

/// Whether the server is in the public list now: running, online for players, listed by its
/// owner, whose account is not disabled.
pub async fn listed(db: &PgPool, server: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(&format!(
        "SELECT EXISTS (SELECT 1 FROM servers s JOIN users u ON u.id = s.owner_id \
             JOIN server_leases l ON l.server_id = s.id \
         WHERE s.id = $1 AND {LISTED} AND s.listed AND u.disabled_at IS NULL)"
    ))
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
