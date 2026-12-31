// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The panel's SQL.

use sqlx::PgPool;
use uuid::Uuid;

use super::model::{Bucket, Hour, Logged, Person, Shared};

/// Housekeeping (`app::jobs`): the log and the figures keep 400 days.
pub const CLEANUP: &[(&str, &str)] = &[
    (
        "server panel log",
        "DELETE FROM server_panel_log WHERE created_at < now() - interval '400 days'",
    ),
    (
        "server figures",
        "DELETE FROM server_figures WHERE hour < now() - interval '400 days'",
    ),
];

/// The server's name, whether `user` owns it, and the rights they were given; none when they have
/// nothing to do with it.
pub async fn access(
    db: &PgPool,
    server: Uuid,
    user: Uuid,
) -> sqlx::Result<Option<(String, bool, Vec<String>)>> {
    sqlx::query_as(
        "SELECT s.name, s.owner_id = $2, coalesce(p.rights, '{}') FROM servers s \
         LEFT JOIN server_panel_people p ON p.server_id = s.id AND p.user_id = $2 \
         WHERE s.id = $1 AND (s.owner_id = $2 OR p.user_id IS NOT NULL)",
    )
    .bind(server)
    .bind(user)
    .fetch_optional(db)
    .await
}

pub async fn people(db: &PgPool, server: Uuid) -> sqlx::Result<Vec<Person>> {
    sqlx::query_as(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {} AS avatar_url, p.rights, p.added_at \
         FROM server_panel_people p JOIN users u ON u.id = p.user_id \
         WHERE p.server_id = $1 ORDER BY p.added_at",
        crate::identity::user::AVATAR_URL_SQL
    ))
    .bind(server)
    .fetch_all(db)
    .await
}

/// The account called `username`.
pub async fn named(db: &PgPool, username: &str) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("SELECT id FROM users WHERE username = $1 AND disabled_at IS NULL")
        .bind(username)
        .fetch_optional(db)
        .await
}

/// Adds `user`, unless the server has `most` people already. False then; someone who is there
/// already gets these rights.
pub async fn add(
    db: &PgPool,
    server: Uuid,
    user: Uuid,
    rights: &[String],
    most: i64,
) -> sqlx::Result<bool> {
    let added = sqlx::query(
        "INSERT INTO server_panel_people (server_id, user_id, rights) SELECT $1, $2, $3 \
         WHERE (SELECT count(*) FROM server_panel_people WHERE server_id = $1 AND user_id <> $2) < $4 \
         ON CONFLICT (server_id, user_id) DO UPDATE SET rights = excluded.rights",
    )
    .bind(server)
    .bind(user)
    .bind(rights)
    .bind(most)
    .execute(db)
    .await?
    .rows_affected();
    Ok(added > 0)
}

/// Whether that person was there.
pub async fn change(
    db: &PgPool,
    server: Uuid,
    user: Uuid,
    rights: &[String],
) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE server_panel_people SET rights = $3 WHERE server_id = $1 AND user_id = $2",
    )
    .bind(server)
    .bind(user)
    .bind(rights)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// Whether that person was there.
pub async fn remove(db: &PgPool, server: Uuid, user: Uuid) -> sqlx::Result<bool> {
    let gone = sqlx::query("DELETE FROM server_panel_people WHERE server_id = $1 AND user_id = $2")
        .bind(server)
        .bind(user)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}

pub async fn shared(db: &PgPool, user: Uuid) -> sqlx::Result<Vec<Shared>> {
    sqlx::query_as(
        "SELECT s.id, s.name, o.username::text AS owner, p.rights, \
         coalesce(l.expires_at > now(), false) AS online \
         FROM server_panel_people p JOIN servers s ON s.id = p.server_id \
         JOIN users o ON o.id = s.owner_id LEFT JOIN server_leases l ON l.server_id = s.id \
         WHERE p.user_id = $1 ORDER BY s.name",
    )
    .bind(user)
    .fetch_all(db)
    .await
}

/// One line of the log.
pub struct Line<'a> {
    pub server: Uuid,
    /// None: the server's own console.
    pub user: Option<Uuid>,
    pub action: &'a str,
    pub target: &'a str,
    pub outcome: &'a str,
}

/// Adds `line`: its id.
pub async fn log(db: &PgPool, line: Line<'_>) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO server_panel_log (id, server_id, user_id, action, target, outcome) \
         VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(line.server)
    .bind(line.user)
    .bind(line.action)
    .bind(line.target)
    .bind(line.outcome)
    .execute(db)
    .await?;
    Ok(id)
}

/// What came of the action of `line`.
pub async fn came(db: &PgPool, line: Uuid, outcome: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE server_panel_log SET outcome = $2 WHERE id = $1")
        .bind(line)
        .bind(outcome)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn logged(
    db: &PgPool,
    server: Uuid,
    before: Option<Uuid>,
    most: i64,
) -> sqlx::Result<Vec<Logged>> {
    sqlx::query_as(
        "SELECT g.id, u.username::text AS username, g.action, g.target, g.outcome, g.created_at \
         FROM server_panel_log g LEFT JOIN users u ON u.id = g.user_id \
         WHERE g.server_id = $1 AND ($2::uuid IS NULL OR g.id < $2) ORDER BY g.id DESC LIMIT $3",
    )
    .bind(server)
    .bind(before)
    .bind(most)
    .fetch_all(db)
    .await
}

/// Keeps the sums of `hour` for this run of the server, in place of those it sent before.
pub async fn keep(db: &PgPool, server: Uuid, run: Uuid, hour: &Hour) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO server_figures (server_id, hour, run, seconds, player_seconds, players_max, \
         joined, left_quit, left_crashed, left_launcher, left_lost, answers, answer_micros, \
         script_millis, memory_max, crashes) VALUES ($1, to_timestamp($2::bigint * 3600), $3, $4, \
         $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16) \
         ON CONFLICT (server_id, hour, run) DO UPDATE SET seconds = excluded.seconds, \
         player_seconds = excluded.player_seconds, players_max = excluded.players_max, \
         joined = excluded.joined, left_quit = excluded.left_quit, \
         left_crashed = excluded.left_crashed, left_launcher = excluded.left_launcher, \
         left_lost = excluded.left_lost, answers = excluded.answers, \
         answer_micros = excluded.answer_micros, script_millis = excluded.script_millis, \
         memory_max = excluded.memory_max, crashes = excluded.crashes",
    )
    .bind(server)
    .bind(hour.hour)
    .bind(run)
    .bind(hour.seconds)
    .bind(hour.player_seconds)
    .bind(hour.players_max)
    .bind(hour.joined)
    .bind(hour.left_quit)
    .bind(hour.left_crashed)
    .bind(hour.left_launcher)
    .bind(hour.left_lost)
    .bind(hour.answers)
    .bind(hour.answer_micros)
    .bind(hour.script_millis)
    .bind(hour.memory_max)
    .bind(hour.crashes)
    .execute(db)
    .await?;
    Ok(())
}

/// The sums of the last `days` days, by `unit` (`hour` or `day`, UTC), oldest first.
pub async fn figures(
    db: &PgPool,
    server: Uuid,
    days: i32,
    unit: &str,
) -> sqlx::Result<Vec<Bucket>> {
    sqlx::query_as(
        "SELECT date_trunc($3, hour, 'UTC') AS at, sum(seconds)::bigint AS seconds, \
         sum(player_seconds)::bigint AS player_seconds, max(players_max) AS players_max, \
         sum(joined)::bigint AS joined, sum(left_quit)::bigint AS left_quit, \
         sum(left_crashed)::bigint AS left_crashed, sum(left_launcher)::bigint AS left_launcher, \
         sum(left_lost)::bigint AS left_lost, sum(answers)::bigint AS answers, \
         sum(answer_micros)::bigint AS answer_micros, sum(script_millis)::bigint AS script_millis, \
         max(memory_max) AS memory_max, sum(crashes)::bigint AS crashes FROM server_figures \
         WHERE server_id = $1 AND hour > now() - make_interval(days => $2) \
         GROUP BY 1 ORDER BY 1",
    )
    .bind(server)
    .bind(days)
    .bind(unit)
    .fetch_all(db)
    .await
}

pub async fn forget_figures(db: &PgPool, server: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM server_figures WHERE server_id = $1")
        .bind(server)
        .execute(db)
        .await?;
    Ok(())
}
