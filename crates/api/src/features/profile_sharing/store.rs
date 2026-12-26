// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Profile sharing's SQL: play sessions, requests and decisions.

use std::collections::BTreeMap;

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::FIELDS;
use super::model::{Person, PlayerRow, PromptRow};
use crate::identity::user::AVATAR_URL_SQL;

/// Housekeeping (`app::jobs`): requests a day after they expire, and play sessions after two
/// days, except a player's newest: it is where they are.
pub const CLEANUP: &[(&str, &str)] = &[
    (
        "profile requests",
        "DELETE FROM profile_requests WHERE expires_at < now() - interval '1 day'",
    ),
    (
        "play sessions",
        "DELETE FROM play_sessions p WHERE started_at < now() - interval '2 days' \
         AND EXISTS (SELECT 1 FROM play_sessions n WHERE n.user_id = p.user_id AND n.started_at > p.started_at)",
    ),
];

/// A play session this new counts as on the server before its heartbeats list the player.
const JOINING_SECONDS: i64 = 180;
/// How recent the server's heartbeat that listed the player must be.
const PRESENCE_SECONDS: i64 = 120;

pub async fn person(db: &PgPool, user: Uuid) -> sqlx::Result<Option<Person>> {
    sqlx::query_as::<_, Person>(
        "SELECT u.email, u.email_verified_at IS NOT NULL AS email_verified, u.about FROM users u \
         WHERE u.id = $1",
    )
    .bind(user)
    .fetch_optional(db)
    .await
}

/// Which of `accounts` are on this server now, by the rule of [`current_session`], and how they are
/// called.
pub async fn players(db: &PgPool, server: Uuid, accounts: &[Uuid]) -> sqlx::Result<Vec<PlayerRow>> {
    sqlx::query_as::<_, PlayerRow>(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL_SQL} AS avatar_path FROM users u \
         JOIN LATERAL (SELECT server_id, started_at FROM play_sessions WHERE user_id = u.id \
                       ORDER BY started_at DESC LIMIT 1) p ON true \
         WHERE u.id = ANY($1) AND p.server_id = $2 \
         AND (p.started_at > now() - make_interval(secs => $3) \
              OR EXISTS (SELECT 1 FROM server_presence sp WHERE sp.user_id = u.id AND sp.server_id = $2 \
                         AND sp.seen_at > now() - make_interval(secs => $4)))",
    ))
    .bind(accounts)
    .bind(server)
    .bind(JOINING_SECONDS as f64)
    .bind(PRESENCE_SECONDS as f64)
    .fetch_all(db)
    .await
}

/// The player's decisions on one server, by field.
pub async fn decisions(
    db: &PgPool,
    user: Uuid,
    server: Uuid,
) -> sqlx::Result<BTreeMap<String, String>> {
    let rows = sqlx::query_as::<_, (String, String)>(
        "SELECT field, decision FROM profile_shares WHERE user_id = $1 AND server_id = $2",
    )
    .bind(user)
    .bind(server)
    .fetch_all(db)
    .await?;
    Ok(rows.into_iter().collect())
}

/// The player's session on this server, when they are on it now: its id and the fields asked
/// in it.
pub async fn current_session(
    db: &PgPool,
    user: Uuid,
    server: Uuid,
) -> sqlx::Result<Option<(Uuid, Vec<String>)>> {
    sqlx::query_as::<_, (Uuid, Vec<String>)>(
        "SELECT p.id, p.asked FROM play_sessions p \
         WHERE p.id = (SELECT id FROM play_sessions WHERE user_id = $1 ORDER BY started_at DESC LIMIT 1) \
         AND p.server_id = $2 \
         AND (p.started_at > now() - make_interval(secs => $3) \
              OR EXISTS (SELECT 1 FROM server_presence sp WHERE sp.user_id = $1 AND sp.server_id = $2 \
                         AND sp.seen_at > now() - make_interval(secs => $4)))",
    )
    .bind(user)
    .bind(server)
    .bind(JOINING_SECONDS as f64)
    .bind(PRESENCE_SECONDS as f64)
    .fetch_optional(db)
    .await
}

/// A new play session, on a server that exists.
pub async fn start_session(db: &PgPool, user: Uuid, server: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO play_sessions (id, user_id, server_id) SELECT $1, $2, id FROM servers WHERE id = $3",
    )
    .bind(Uuid::now_v7())
    .bind(user)
    .bind(server)
    .execute(db)
    .await?;
    Ok(())
}

/// Marks the fields asked in the session, in the statement that checks none was: two calls at
/// once prompt once. Whether it did.
pub async fn mark_asked(db: &PgPool, session: Uuid, fields: &[&str]) -> sqlx::Result<bool> {
    let marked = sqlx::query(
        "UPDATE play_sessions SET asked = asked || $2::text[] WHERE id = $1 AND NOT (asked && $2::text[])",
    )
    .bind(session)
    .bind(fields)
    .execute(db)
    .await?
    .rows_affected();
    Ok(marked == 1)
}

pub struct NewRequest<'a> {
    pub id: Uuid,
    pub session: Uuid,
    pub user: Uuid,
    pub server: Uuid,
    pub fields: &'a [&'a str],
    pub ask: &'a [&'a str],
    pub seconds: i64,
}

pub async fn insert_request(db: &PgPool, request: NewRequest<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO profile_requests (id, session_id, user_id, server_id, fields, ask, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
    )
    .bind(request.id)
    .bind(request.session)
    .bind(request.user)
    .bind(request.server)
    .bind(request.fields)
    .bind(request.ask)
    .bind(request.seconds as f64)
    .execute(db)
    .await?;
    Ok(())
}

/// The server's requests among `ids`: id, player, fields, and whether it is still pending.
pub async fn requests(
    db: &PgPool,
    server: Uuid,
    ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, Uuid, Vec<String>, bool)>> {
    sqlx::query_as::<_, (Uuid, Uuid, Vec<String>, bool)>(
        "SELECT id, user_id, fields, answered_at IS NULL AND expires_at > now() FROM profile_requests \
         WHERE server_id = $1 AND id = ANY($2)",
    )
    .bind(server)
    .bind(ids)
    .fetch_all(db)
    .await
}

/// A request of the player's, as their launcher shows it.
pub async fn prompt(db: &PgPool, id: Uuid, user: Uuid) -> sqlx::Result<Option<PromptRow>> {
    sqlx::query_as::<_, PromptRow>(
        "SELECT s.id AS server_id, s.name, r.ask, r.answered_at IS NULL AND r.expires_at > now() AS pending, \
         greatest(0, ceil(extract(epoch FROM r.expires_at - now())))::bigint AS expires_in \
         FROM profile_requests r JOIN servers s ON s.id = r.server_id WHERE r.id = $1 AND r.user_id = $2",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(db)
    .await
}

/// Settles a pending request of the player's, in the statement that checks it is pending: an
/// answer counts once. Its server and the fields it asks.
pub async fn settle(
    db: &mut PgConnection,
    id: Uuid,
    user: Uuid,
) -> sqlx::Result<Option<(Uuid, Vec<String>)>> {
    sqlx::query_as::<_, (Uuid, Vec<String>)>(
        "UPDATE profile_requests SET answered_at = now() \
         WHERE id = $1 AND user_id = $2 AND answered_at IS NULL AND expires_at > now() \
         RETURNING server_id, ask",
    )
    .bind(id)
    .bind(user)
    .fetch_optional(db)
    .await
}

pub async fn request_exists(db: &mut PgConnection, id: Uuid, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profile_requests WHERE id = $1 AND user_id = $2)",
    )
    .bind(id)
    .bind(user)
    .fetch_one(db)
    .await
}

/// Records the player's decisions for the server in one statement: (field, decision, keep
/// shared), each field once. Keep shared: a `shared` decision stays as it is.
pub async fn decide(
    db: &mut PgConnection,
    user: Uuid,
    server: Uuid,
    decisions: &[(&str, &str, bool)],
) -> sqlx::Result<()> {
    let fields: Vec<&str> = decisions.iter().map(|decision| decision.0).collect();
    let chosen: Vec<&str> = decisions.iter().map(|decision| decision.1).collect();
    let keep_shared: Vec<bool> = decisions.iter().map(|decision| decision.2).collect();
    sqlx::query(
        "INSERT INTO profile_shares (user_id, server_id, field, decision) \
         SELECT $1, $2, d.field, d.decision \
         FROM unnest($3::text[], $4::text[], $5::bool[]) AS d (field, decision, keep_shared) \
         WHERE NOT (d.keep_shared AND EXISTS (SELECT 1 FROM profile_shares s WHERE s.user_id = $1 \
             AND s.server_id = $2 AND s.field = d.field AND s.decision = 'shared')) \
         ON CONFLICT (user_id, server_id, field) DO UPDATE SET decision = EXCLUDED.decision, decided_at = now()",
    )
    .bind(user)
    .bind(server)
    .bind(&fields)
    .bind(&chosen)
    .bind(&keep_shared)
    .execute(db)
    .await?;
    Ok(())
}

/// Every decision of the player's (on one server, when given): server id and name, field,
/// decision, when; by server name.
pub async fn shares(
    db: &PgPool,
    user: Uuid,
    server: Option<Uuid>,
) -> sqlx::Result<Vec<(Uuid, String, String, String, OffsetDateTime)>> {
    sqlx::query_as::<_, (Uuid, String, String, String, OffsetDateTime)>(
        "SELECT s.id, s.name, ps.field, ps.decision, ps.decided_at FROM profile_shares ps \
         JOIN servers s ON s.id = ps.server_id WHERE ps.user_id = $1 AND ($2::uuid IS NULL OR ps.server_id = $2) \
         AND ps.field = ANY($3) \
         ORDER BY lower(s.name), s.id",
    )
    .bind(user)
    .bind(server)
    .bind(FIELDS.as_slice())
    .fetch_all(db)
    .await
}

/// Whether a server has this id.
pub async fn server_exists(db: &PgPool, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM servers WHERE id = $1)")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Whether the player decided anything for the server.
pub async fn any_decision(db: &PgPool, user: Uuid, server: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profile_shares WHERE user_id = $1 AND server_id = $2)",
    )
    .bind(user)
    .bind(server)
    .fetch_one(db)
    .await
}

/// Sets one field's decision.
pub async fn set(
    db: &PgPool,
    user: Uuid,
    server: Uuid,
    field: &str,
    decision: &str,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO profile_shares (user_id, server_id, field, decision) VALUES ($1, $2, $3, $4) \
         ON CONFLICT (user_id, server_id, field) DO UPDATE SET decision = EXCLUDED.decision, decided_at = now()",
    )
    .bind(user)
    .bind(server)
    .bind(field)
    .bind(decision)
    .execute(db)
    .await?;
    Ok(())
}

/// Forgets the server's `never` decisions.
pub async fn forget_never(db: &PgPool, user: Uuid, server: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM profile_shares WHERE user_id = $1 AND server_id = $2 AND decision = 'never'",
    )
    .bind(user)
    .bind(server)
    .execute(db)
    .await?;
    Ok(())
}
