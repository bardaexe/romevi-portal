// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The hosting SQL: leases, the hourly player peak and presence.

use sqlx::PgPool;
use uuid::Uuid;

/// Housekeeping (`app::jobs`): leases and presence ten minutes after they end, player hours
/// after two days.
pub const CLEANUP: &[(&str, &str)] = &[
    (
        "server leases",
        "DELETE FROM server_leases WHERE expires_at < now() - interval '10 minutes'",
    ),
    (
        "player hours",
        "DELETE FROM server_player_hours WHERE hour < now() - interval '2 days'",
    ),
    (
        "presence",
        "DELETE FROM server_presence WHERE seen_at < now() - interval '10 minutes'",
    ),
];

/// A session's lease as the server asked for it.
pub struct NewLease {
    pub server_id: Uuid,
    pub instance_id: Uuid,
    pub address: String,
    pub port: i32,
    pub hostname: String,
    pub game_mode: String,
    pub version: String,
    pub players: i32,
    pub max_players: i32,
    pub seconds: i64,
    pub key: [u8; 32],
}

/// Takes or renews the license's lease: one conditional upsert, so a second instance with the
/// same key gets nothing while the first one's lease lives. The last probe's result stays only
/// while the server is reached the same way: same address, port, protocol and key. The port
/// outside is unknown again until a heartbeat says it, and the players are written afresh. Some:
/// taken.
pub async fn take_lease(db: &PgPool, lease: &NewLease) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO server_leases (server_id, instance_id, address, port, hostname, game_mode, version, players, \
             max_players, started_at, heartbeat_at, expires_at, probed_at, transport_key) \
         VALUES ($1, $2, $3::inet, $4, $5, $6, $7, $8, $9, now(), now(), now() + make_interval(secs => $10), now(), $11) \
         ON CONFLICT (server_id) DO UPDATE SET \
             started_at = CASE WHEN server_leases.instance_id = EXCLUDED.instance_id \
                 THEN server_leases.started_at ELSE now() END, \
             reachable_at = CASE WHEN server_leases.address = EXCLUDED.address AND server_leases.port = EXCLUDED.port \
                 AND server_leases.version = EXCLUDED.version \
                 AND server_leases.transport_key IS NOT DISTINCT FROM EXCLUDED.transport_key \
                 THEN server_leases.reachable_at END, \
             probe_error = CASE WHEN server_leases.address = EXCLUDED.address AND server_leases.port = EXCLUDED.port \
                 AND server_leases.version = EXCLUDED.version \
                 AND server_leases.transport_key IS NOT DISTINCT FROM EXCLUDED.transport_key \
                 THEN server_leases.probe_error END, \
             probed_at = now(), \
             instance_id = EXCLUDED.instance_id, address = EXCLUDED.address, port = EXCLUDED.port, \
             hostname = EXCLUDED.hostname, game_mode = EXCLUDED.game_mode, version = EXCLUDED.version, \
             players = EXCLUDED.players, max_players = EXCLUDED.max_players, heartbeat_at = now(), \
             expires_at = EXCLUDED.expires_at, transport_key = EXCLUDED.transport_key, \
             outside_port = NULL, presence_hash = NULL, presence_written_at = NULL \
         WHERE server_leases.instance_id = EXCLUDED.instance_id OR server_leases.expires_at <= now() \
         RETURNING server_id",
    )
    .bind(lease.server_id)
    .bind(lease.instance_id)
    .bind(&lease.address)
    .bind(lease.port)
    .bind(&lease.hostname)
    .bind(&lease.game_mode)
    .bind(&lease.version)
    .bind(lease.players)
    .bind(lease.max_players)
    .bind(lease.seconds as f64)
    .bind(&lease.key[..])
    .fetch_optional(db)
    .await
}

/// Seconds until another instance's lease on the server runs out.
pub async fn seconds_left(db: &PgPool, server_id: Uuid) -> sqlx::Result<i64> {
    Ok(sqlx::query_scalar(
        "SELECT greatest(0, ceil(extract(epoch FROM expires_at - now())))::bigint FROM server_leases WHERE server_id = $1",
    )
    .bind(server_id)
    .fetch_optional(db)
    .await?
    .unwrap_or(0))
}

/// Renews the instance's live lease with the players it reports and, when it still held it,
/// records the hour's peak (as [`record_peak`]) and renews the `seen_at` of its players' rows
/// once they are `presence_seen` seconds old (only when the heartbeat names its players). One
/// statement. None: the lease is lost. Some: whether the player list (`presence_hash`, the
/// hash of the accounts named; None when the heartbeat names none) must be written: it differs
/// from what the lease last wrote, or that is `presence_rewrite` seconds old.
pub async fn renew(
    db: &PgPool,
    (server_id, instance): (Uuid, Uuid),
    players: (i32, i32),
    outside_port: Option<i32>,
    seconds: i64,
    presence_hash: Option<i64>,
    (presence_rewrite, presence_seen): (i64, i64),
) -> sqlx::Result<Option<bool>> {
    sqlx::query_scalar(
        "WITH renewed AS ( \
             UPDATE server_leases SET players = $3, max_players = $4, heartbeat_at = now(), \
                 expires_at = now() + make_interval(secs => $5), \
                 outside_port = $6 \
             WHERE server_id = $1 AND instance_id = $2 AND expires_at > now() \
             RETURNING server_id, ($7::bigint IS NOT NULL AND (presence_hash IS DISTINCT FROM $7 \
                 OR presence_written_at IS NULL \
                 OR presence_written_at < now() - make_interval(secs => $8))) AS presence_due), \
         peak AS ( \
             INSERT INTO server_player_hours (server_id, hour, peak) \
             SELECT server_id, date_trunc('hour', now()), $3 FROM renewed \
             ON CONFLICT (server_id, hour) DO UPDATE SET peak = greatest(server_player_hours.peak, EXCLUDED.peak)), \
         seen AS ( \
             UPDATE server_presence p SET seen_at = now() FROM renewed r \
             WHERE p.server_id = r.server_id AND $7::bigint IS NOT NULL \
                 AND p.seen_at < now() - make_interval(secs => $9)) \
         SELECT presence_due FROM renewed",
    )
    .bind(server_id)
    .bind(instance)
    .bind(players.0)
    .bind(players.1)
    .bind(seconds as f64)
    .bind(outside_port)
    .bind(presence_hash)
    .bind(presence_rewrite as f64)
    .bind(presence_seen as f64)
    .fetch_optional(db)
    .await
}

/// The most players this hour; the 24-hour peak is the largest of the last 24 hours.
pub async fn record_peak(db: &PgPool, server_id: Uuid, players: i32) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO server_player_hours (server_id, hour, peak) VALUES ($1, date_trunc('hour', now()), $2) \
         ON CONFLICT (server_id, hour) DO UPDATE SET peak = greatest(server_player_hours.peak, EXCLUDED.peak)",
    )
    .bind(server_id)
    .bind(players)
    .execute(db)
    .await?;
    Ok(())
}

/// Who plays on the server now: these accounts (those that exist), no one else; and what the
/// lease wrote (`hash`, now). One statement. A player taken over from another server makes that
/// server's lease write its list again at its next heartbeat.
pub async fn record_presence(
    db: &PgPool,
    (server_id, instance): (Uuid, Uuid),
    accounts: &[Uuid],
    hash: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "WITH moved AS ( \
             UPDATE server_leases SET presence_hash = NULL WHERE server_id IN ( \
                 SELECT server_id FROM server_presence WHERE user_id = ANY($3) AND server_id <> $1)), \
         gone AS ( \
             DELETE FROM server_presence WHERE server_id = $1 AND NOT (user_id = ANY($3))), \
         here AS ( \
             INSERT INTO server_presence (user_id, server_id, seen_at) \
             SELECT id, $1, now() FROM users WHERE id = ANY($3) \
             ON CONFLICT (user_id) DO UPDATE SET server_id = EXCLUDED.server_id, seen_at = now()) \
         UPDATE server_leases SET presence_hash = $4, presence_written_at = now() \
         WHERE server_id = $1 AND instance_id = $2",
    )
    .bind(server_id)
    .bind(instance)
    .bind(accounts)
    .bind(hash)
    .execute(db)
    .await?;
    Ok(())
}

/// Frees the license at once, and nobody plays there any more.
pub async fn release(db: &PgPool, server_id: Uuid, instance: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1 AND instance_id = $2")
        .bind(server_id)
        .bind(instance)
        .execute(db)
        .await?;
    sqlx::query("DELETE FROM server_presence WHERE server_id = $1")
        .bind(server_id)
        .execute(db)
        .await?;
    Ok(())
}

/// Whether the instance holds the server's live lease.
pub async fn holds_lease(db: &PgPool, server_id: Uuid, instance: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM server_leases WHERE server_id = $1 AND instance_id = $2 AND expires_at > now())",
    )
    .bind(server_id)
    .bind(instance)
    .fetch_one(db)
    .await
}
