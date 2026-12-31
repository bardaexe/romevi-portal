// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The whitelist's SQL.

use sqlx::{PgPool, Postgres, Transaction};
use time::OffsetDateTime;
use uuid::Uuid;

use super::model::{About, Allowed, Player, Set, State};

/// Housekeeping (`app::jobs`): a place on the list goes a month after it ended.
pub const CLEANUP: &[(&str, &str)] = &[(
    "whitelist places that ended",
    "DELETE FROM server_whitelist_entries WHERE ends_at < now() - interval '30 days'",
)];

/// A list's revision. The counts and the newest person's date are in it because rows also go
/// without a change here: with a deleted account, or when a place ended long ago, and as the
/// panel's people come and go.
const REVISION: &str = "concat_ws('.', w.changes, \
     (SELECT count(*) FROM server_whitelist_entries e WHERE e.server_id = w.server_id), \
     (SELECT concat_ws('.', count(*), extract(epoch FROM max(p.added_at))) \
      FROM server_panel_people p WHERE p.server_id = w.server_id))";

/// None: this server's whitelist was never touched.
pub async fn state(db: &PgPool, server: Uuid) -> sqlx::Result<Option<State>> {
    sqlx::query_as(&format!(
        "SELECT w.enabled, w.message, w.locked, w.taken, {REVISION} AS revision \
         FROM server_whitelists w WHERE w.server_id = $1"
    ))
    .bind(server)
    .fetch_optional(db)
    .await
}

pub async fn set_locked(db: &PgPool, server: Uuid, locked: bool) -> sqlx::Result<()> {
    // No row and not locked is what a server without a row is.
    sqlx::query(
        "INSERT INTO server_whitelists (server_id, locked) SELECT $1, $2 \
         WHERE $2 OR EXISTS (SELECT 1 FROM server_whitelists WHERE server_id = $1) \
         ON CONFLICT (server_id) DO UPDATE SET locked = excluded.locked \
         WHERE server_whitelists.locked <> excluded.locked",
    )
    .bind(server)
    .bind(locked)
    .execute(db)
    .await?;
    Ok(())
}

/// Begins a change of `server`'s whitelist: counted, and the only one until it is committed.
async fn begin(db: &PgPool, server: Uuid) -> sqlx::Result<Transaction<'static, Postgres>> {
    let mut change = db.begin().await?;
    sqlx::query(
        "INSERT INTO server_whitelists (server_id, changes) VALUES ($1, 1) \
         ON CONFLICT (server_id) DO UPDATE SET changes = server_whitelists.changes + 1",
    )
    .bind(server)
    .execute(&mut *change)
    .await?;
    Ok(change)
}

pub async fn set(db: &PgPool, server: Uuid, set: &Set) -> sqlx::Result<()> {
    let mut change = begin(db, server).await?;
    sqlx::query(
        "UPDATE server_whitelists SET enabled = coalesce($2, enabled), \
         message = coalesce($3, message) WHERE server_id = $1",
    )
    .bind(server)
    .bind(set.enabled)
    .bind(&set.message)
    .execute(&mut *change)
    .await?;
    change.commit().await
}

/// The accounts with these usernames or ids: (id, username).
pub async fn accounts(db: &PgPool, names: &[String]) -> sqlx::Result<Vec<(Uuid, String)>> {
    let ids: Vec<Uuid> = names.iter().filter_map(|name| name.parse().ok()).collect();
    sqlx::query_as(
        "SELECT id, username::text FROM users \
         WHERE disabled_at IS NULL AND (username = ANY($1::text[]::citext[]) OR id = ANY($2))",
    )
    .bind(names)
    .bind(ids)
    .fetch_all(db)
    .await
}

/// Adds `users`, by someone here or by the server's console (none): how many. Someone who is on
/// the list stays as they are, unless their time there ended. None, and nothing done, when the list would have more than `most`.
pub async fn add(
    db: &PgPool,
    server: Uuid,
    users: &[Uuid],
    about: &About,
    by: Option<Uuid>,
    most: i64,
) -> sqlx::Result<Option<usize>> {
    let mut change = begin(db, server).await?;
    let added = sqlx::query(
        "INSERT INTO server_whitelist_entries AS e (server_id, user_id, note, ends_at, added_by, by_console) \
         SELECT $1, u, $3, $4, $5, $5 IS NULL FROM unnest($2::uuid[]) u \
         ON CONFLICT (server_id, user_id) DO UPDATE SET note = excluded.note, ends_at = excluded.ends_at, \
         added_by = excluded.added_by, by_console = excluded.by_console, added_at = now() \
         WHERE e.ends_at <= now()",
    )
    .bind(server)
    .bind(users)
    .bind(&about.note)
    .bind(about.ends_at)
    .bind(by)
    .execute(&mut *change)
    .await?
    .rows_affected();
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM server_whitelist_entries WHERE server_id = $1")
            .bind(server)
            .fetch_one(&mut *change)
            .await?;
    if count > most {
        change.rollback().await?;
        return Ok(None);
    }
    change.commit().await?;
    Ok(Some(usize::try_from(added).unwrap_or(usize::MAX)))
}

/// The username of the player changed; none when they are not on the list. Without a `note` theirs
/// stays.
pub async fn change(
    db: &PgPool,
    server: Uuid,
    user: Uuid,
    note: Option<&str>,
    ends_at: Option<OffsetDateTime>,
) -> sqlx::Result<Option<String>> {
    let mut change = begin(db, server).await?;
    let name = sqlx::query_scalar(
        "UPDATE server_whitelist_entries e SET note = coalesce($3, e.note), ends_at = $4 FROM users u \
         WHERE e.server_id = $1 AND e.user_id = $2 AND u.id = e.user_id RETURNING u.username::text",
    )
    .bind(server)
    .bind(user)
    .bind(note)
    .bind(ends_at)
    .fetch_optional(&mut *change)
    .await?;
    change.commit().await?;
    Ok(name)
}

/// The username of the player removed; none when they were not on the list.
pub async fn remove(db: &PgPool, server: Uuid, user: Uuid) -> sqlx::Result<Option<String>> {
    let mut change = begin(db, server).await?;
    let name = sqlx::query_scalar(
        "DELETE FROM server_whitelist_entries e USING users u \
         WHERE e.server_id = $1 AND e.user_id = $2 AND u.id = e.user_id RETURNING u.username::text",
    )
    .bind(server)
    .bind(user)
    .fetch_optional(&mut *change)
    .await?;
    change.commit().await?;
    Ok(name)
}

/// Those of the list whose name, or whose note, holds the pattern `like` (none: everyone), by
/// name; and how many there are in all.
pub async fn players(
    db: &PgPool,
    server: Uuid,
    like: Option<&str>,
    offset: i64,
    most: i64,
) -> sqlx::Result<(i64, Vec<Player>)> {
    const FOUND: &str = "e.server_id = $1 AND ($2::text IS NULL OR u.username::text ILIKE $2 \
         OR u.nickname ILIKE $2 OR e.note ILIKE $2)";
    let total = sqlx::query_scalar(&format!(
        "SELECT count(*) FROM server_whitelist_entries e JOIN users u ON u.id = e.user_id WHERE {FOUND}"
    ))
    .bind(server)
    .bind(like)
    .fetch_one(db)
    .await?;
    let players = sqlx::query_as(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {} AS avatar_url, e.note, e.ends_at, \
         a.username::text AS added_by, e.by_console, e.added_at \
         FROM server_whitelist_entries e JOIN users u ON u.id = e.user_id \
         LEFT JOIN users a ON a.id = e.added_by WHERE {FOUND} ORDER BY u.username LIMIT $3 OFFSET $4",
        crate::identity::user::AVATAR_URL_SQL
    ))
    .bind(server)
    .bind(like)
    .bind(most)
    .bind(offset)
    .fetch_all(db)
    .await?;
    Ok((total, players))
}

/// Everyone on the list whose time there has not ended.
pub async fn allowed(db: &PgPool, server: Uuid) -> sqlx::Result<Vec<Allowed>> {
    sqlx::query_as(
        "SELECT u.id AS account, u.username::text AS name, extract(epoch FROM e.ends_at)::bigint AS until \
         FROM server_whitelist_entries e JOIN users u ON u.id = e.user_id \
         WHERE e.server_id = $1 AND (e.ends_at IS NULL OR e.ends_at > now()) ORDER BY u.username",
    )
    .bind(server)
    .fetch_all(db)
    .await
}

/// The people of the server's panel.
pub async fn staff(db: &PgPool, server: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT user_id FROM server_panel_people WHERE server_id = $1")
        .bind(server)
        .fetch_all(db)
        .await
}

/// The server takes the list of `revision` now.
pub async fn taken(db: &PgPool, server: Uuid, revision: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE server_whitelists SET taken = $2 WHERE server_id = $1 AND taken IS DISTINCT FROM $2",
    )
    .bind(server)
    .bind(revision)
    .execute(db)
    .await?;
    Ok(())
}
