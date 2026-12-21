// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The probe's SQL: which leases are due, and what a probe found.

use std::time::Duration;

use sqlx::PgPool;
use uuid::Uuid;

use super::{Due, UNPLACED};

/// Seconds between two probes of a lease.
pub const PROBE_EVERY_SECONDS: i64 = 50;

/// What a claim got: the leases due, now marked probed, and how long until the next lease that
/// is not due yet will be.
#[derive(Debug)]
pub struct Claimed {
    pub due: Vec<Due>,
    /// Until the next lease not due yet is; None when no other live lease waits.
    pub next_in: Option<Duration>,
}

/// One row of a claim: a lease claimed (the lease's fields), or none (only `seconds`).
#[derive(sqlx::FromRow)]
struct ClaimRow {
    server_id: Option<Uuid>,
    address: Option<String>,
    port: Option<i32>,
    version: Option<String>,
    transport_key: Option<Vec<u8>>,
    seconds: Option<f64>,
}

/// Claims up to `limit` live leases not probed in the last [`PROBE_EVERY_SECONDS`] (never
/// probed first; relayed leases waiting for their relay never), and marks them probed now. Atomic: concurrent claims, from any instance, never
/// return the same lease. In the same statement: how long until the first of the other live
/// leases is due (as they were before this claim, so the ones claimed are not among them).
pub async fn claim(db: &PgPool, limit: i64) -> sqlx::Result<Claimed> {
    let rows = sqlx::query_as::<_, ClaimRow>(
        "WITH claimed AS ( \
             UPDATE server_leases SET probed_at = now() WHERE server_id IN ( \
                 SELECT server_id FROM server_leases \
                 WHERE expires_at > now() AND NOT (relayed AND address = $3::inet) \
                     AND (probed_at IS NULL OR probed_at < now() - make_interval(secs => $2)) \
                 ORDER BY probed_at NULLS FIRST LIMIT $1 FOR UPDATE SKIP LOCKED) \
             RETURNING server_id, host(address) AS address, port, version, transport_key), \
         waiting AS ( \
             SELECT extract(epoch FROM min(probed_at) + make_interval(secs => $2) - now())::float8 AS seconds \
             FROM server_leases \
             WHERE expires_at > now() AND probed_at >= now() - make_interval(secs => $2) \
                 AND NOT (relayed AND address = $3::inet)) \
         SELECT c.server_id, c.address, c.port, c.version, c.transport_key, w.seconds \
         FROM waiting w LEFT JOIN claimed c ON true",
    )
    .bind(limit)
    .bind(PROBE_EVERY_SECONDS as f64)
    .bind(UNPLACED)
    .fetch_all(db)
    .await?;
    let next_in = rows
        .first()
        .and_then(|row| row.seconds)
        .map(|seconds| Duration::try_from_secs_f64(seconds.max(0.0)).unwrap_or(Duration::ZERO));
    let due = rows
        .into_iter()
        .filter_map(|row| {
            Some(Due {
                server_id: row.server_id?,
                address: row.address?,
                port: row.port?,
                version: row.version?,
                transport_key: row.transport_key,
            })
        })
        .collect();
    Ok(Claimed { due, next_in })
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
