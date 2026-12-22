// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The SQL of the anti-cheat's public part.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::platform::http::ClientIp;

/// What a join has to know about the server.
#[derive(sqlx::FromRow)]
pub struct Server {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub project_test: bool,
    /// The owner has the developer role (or admin, which includes it) and is not disabled.
    pub owner_is_developer: bool,
    /// It runs, and its key is on no other running server.
    pub key_is_its_own: bool,
    /// It runs and asks for the anti-cheat.
    pub asks_for_guard: bool,
}

pub async fn server(db: &PgPool, id: Uuid) -> sqlx::Result<Option<Server>> {
    sqlx::query_as(
        "SELECT s.id, s.owner_id, s.project_test, \
             (u.disabled_at IS NULL AND u.roles && ARRAY['developer', 'admin']) AS owner_is_developer, \
             (l.transport_key IS NOT NULL AND NOT EXISTS (SELECT 1 FROM server_leases o WHERE o.server_id <> s.id \
                 AND o.transport_key = l.transport_key AND o.expires_at > now())) AS key_is_its_own, \
             coalesce(l.guard IN ('standard', 'strict'), false) AS asks_for_guard \
         FROM servers s JOIN users u ON u.id = s.owner_id \
         LEFT JOIN server_leases l ON l.server_id = s.id AND l.expires_at > now() WHERE s.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await
}

/// What a banned player is told while the service is down.
#[derive(Serialize, sqlx::FromRow)]
pub struct Notice {
    number: i64,
    #[serde(with = "time::serde::rfc3339::option")]
    since: Option<OffsetDateTime>,
    category: Option<String>,
}

/// The account's ban from every server, as followed.
pub async fn standing(db: &PgPool, account: Uuid) -> sqlx::Result<Option<Notice>> {
    sqlx::query_as(
        "SELECT case_number AS number, since, category FROM account_standing \
         WHERE account_id = $1 AND case_number IS NOT NULL",
    )
    .bind(account)
    .fetch_optional(db)
    .await
}

/// Records a ticket for a project test server, in the audit log. Unlike other entries a failed
/// write is an error: no such ticket goes out unrecorded.
pub async fn record_test_join(
    db: &PgPool,
    account: Uuid,
    ip: ClientIp,
    detail: Value,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO audit_log (user_id, ip, action, detail) \
         VALUES ($1, $2::inet, 'guard.project_test_join', $3)",
    )
    .bind(account)
    .bind(ip.0.to_string())
    .bind(detail)
    .execute(db)
    .await?;
    Ok(())
}

#[derive(Serialize, sqlx::FromRow)]
pub struct TestJoin {
    #[serde(with = "time::serde::rfc3339")]
    at: OffsetDateTime,
    account: Option<Uuid>,
    username: Option<String>,
    /// The server, the level or `no guard`, the guard session and the ticket's id.
    detail: Value,
}

/// The newest 200.
pub async fn test_joins(db: &PgPool) -> sqlx::Result<Vec<TestJoin>> {
    sqlx::query_as(
        "SELECT a.created_at AS at, a.user_id AS account, u.username::text AS username, a.detail \
         FROM audit_log a LEFT JOIN users u ON u.id = a.user_id \
         WHERE a.action = 'guard.project_test_join' ORDER BY a.created_at DESC LIMIT 200",
    )
    .fetch_all(db)
    .await
}

pub async fn is_reviewer(db: &PgPool, account: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT guard_reviewer FROM users WHERE id = $1")
        .bind(account)
        .fetch_one(db)
        .await
}

/// Whoever may review, in a `WHERE` on `users`.
const REVIEWS: &str = "disabled_at IS NULL AND (guard_reviewer OR 'admin' = ANY(roles))";

/// How many people may review, or with `admins` only the admins among them: the service is told
/// when there is only one.
pub async fn staff_count(db: &PgPool, admins: bool) -> sqlx::Result<i64> {
    sqlx::query_scalar(&format!(
        "SELECT count(*) FROM users WHERE {REVIEWS} AND (NOT $1 OR 'admin' = ANY(roles))"
    ))
    .bind(admins)
    .fetch_one(db)
    .await
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Reviewer {
    id: Uuid,
    username: String,
    reviewer: bool,
    admin: bool,
}

pub async fn reviewers(db: &PgPool) -> sqlx::Result<Vec<Reviewer>> {
    sqlx::query_as(&format!(
        "SELECT id, username::text AS username, guard_reviewer AS reviewer, 'admin' = ANY(roles) AS admin \
         FROM users WHERE {REVIEWS} ORDER BY users.username"
    ))
    .fetch_all(db)
    .await
}

/// Whether the account exists.
pub async fn set_reviewer(db: &PgPool, account: Uuid, reviewer: bool) -> sqlx::Result<bool> {
    let set = sqlx::query("UPDATE users SET guard_reviewer = $2, updated_at = now() WHERE id = $1")
        .bind(account)
        .bind(reviewer)
        .execute(db)
        .await?;
    Ok(set.rows_affected() > 0)
}

/// A change of standing, as the service tells it. No case number: not banned.
#[derive(Deserialize)]
pub struct Change {
    pub number: i64,
    account: Uuid,
    case_number: Option<i64>,
    #[serde(with = "time::serde::rfc3339::option")]
    since: Option<OffsetDateTime>,
    category: Option<String>,
}

/// The last change followed; 0 before the first.
pub async fn last_change(db: &PgPool) -> sqlx::Result<i64> {
    let last: Option<i64> = sqlx::query_scalar("SELECT last_change FROM guard_sync")
        .fetch_optional(db)
        .await?;
    Ok(last.unwrap_or(0))
}

/// Writes the changes up to `newest`. Accounts that no longer exist are left out, and a change
/// never replaces a later one.
pub async fn followed(db: &PgPool, newest: i64, changes: &[Change]) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    for change in changes {
        sqlx::query(
            "INSERT INTO account_standing (account_id, case_number, since, category, change) \
             SELECT id, $2, $3, $4, $5 FROM users WHERE id = $1 \
             ON CONFLICT (account_id) DO UPDATE SET case_number = EXCLUDED.case_number, since = EXCLUDED.since, \
                 category = EXCLUDED.category, change = EXCLUDED.change \
             WHERE account_standing.change <= EXCLUDED.change",
        )
        .bind(change.account)
        .bind(change.case_number)
        .bind(change.since)
        .bind(&change.category)
        .bind(change.number)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query(
        "INSERT INTO guard_sync (last_change) VALUES ($1) ON CONFLICT (only_row) DO UPDATE \
         SET last_change = EXCLUDED.last_change WHERE guard_sync.last_change < EXCLUDED.last_change",
    )
    .bind(newest)
    .execute(&mut *tx)
    .await?;
    tx.commit().await
}

/// Notes a deletion for the service, if this portal has or had one.
pub async fn delete_later(db: &PgPool, account: Uuid, configured: bool) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO guard_deletions (account_id) SELECT $1 WHERE $2 OR EXISTS (SELECT 1 FROM guard_sync) \
         ON CONFLICT DO NOTHING",
    )
    .bind(account)
    .bind(configured)
    .execute(db)
    .await?;
    Ok(())
}

/// Accounts that are gone and the service does not know it yet.
pub async fn deletions(db: &PgPool) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT account_id FROM guard_deletions d \
         WHERE NOT EXISTS (SELECT 1 FROM users u WHERE u.id = d.account_id) ORDER BY asked_at LIMIT 200",
    )
    .fetch_all(db)
    .await
}

pub async fn deletion_done(db: &PgPool, account: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM guard_deletions WHERE account_id = $1")
        .bind(account)
        .execute(db)
        .await?;
    Ok(())
}

/// The usernames of the accounts among `ids` that exist.
pub async fn account_names(db: &PgPool, ids: &[Uuid]) -> sqlx::Result<Vec<(Uuid, String)>> {
    sqlx::query_as("SELECT id, username::text FROM users WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(db)
        .await
}

/// The names of the servers among `ids` that exist.
pub async fn server_names(db: &PgPool, ids: &[Uuid]) -> sqlx::Result<Vec<(Uuid, String)>> {
    sqlx::query_as("SELECT id, name FROM servers WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(db)
        .await
}
