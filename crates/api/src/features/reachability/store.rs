// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The probe's SQL: which leases are due, and what a probe found.

use sqlx::PgPool;

use super::Due;

/// Claims up to `limit` live leases not probed in the last 50 seconds (never probed first), and
/// marks them probed now. Atomic: concurrent claims, from any instance, never return the same
/// lease.
pub async fn claim(db: &PgPool, limit: i64) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as::<_, Due>(
        "UPDATE server_leases SET probed_at = now() WHERE server_id IN ( \
             SELECT server_id FROM server_leases \
             WHERE expires_at > now() AND (probed_at IS NULL OR probed_at < now() - interval '50 seconds') \
             ORDER BY probed_at NULLS FIRST LIMIT $1 FOR UPDATE SKIP LOCKED) \
         RETURNING server_id, host(address) AS address, port, version, transport_key",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Stores a probe's result on the lease, if it still has the address, port and key probed.
/// Answers whether the server just became listed (it was not reachable before).
pub async fn record(db: &PgPool, due: &Due, result: Result<(), &str>) -> sqlx::Result<bool> {
    let was: Option<bool> = sqlx::query_scalar(
        "UPDATE server_leases l SET probe_error = $4, \
             reachable_at = CASE WHEN $4::text IS NULL THEN now() ELSE l.reachable_at END \
         FROM server_leases o \
         WHERE o.server_id = l.server_id AND l.server_id = $1 AND l.address = $2::inet AND l.port = $3 \
             AND l.transport_key IS NOT DISTINCT FROM $5 \
         RETURNING coalesce(o.reachable_at > now() - interval '3 minutes', false)",
    )
    .bind(due.server_id)
    .bind(&due.address)
    .bind(due.port)
    .bind(result.err())
    .bind(due.transport_key.as_deref())
    .fetch_optional(db)
    .await?;
    Ok(result.is_ok() && was == Some(false))
}
