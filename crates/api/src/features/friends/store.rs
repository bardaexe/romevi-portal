// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The friends' SQL: friendships (one row per pair; `accepted_at` set once both agree) and
//! blocks.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{FriendRow, Person};
use crate::identity::user::AVATAR_URL_SQL;

/// How long after it last read its friends list an account still shows as online.
const ONLINE_FOR: &str = "3 minutes";

/// Reading the list is the sign of life: at most one write a minute per account.
pub async fn touch_seen(db: &PgPool, me: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET seen_at = now() \
         WHERE id = $1 AND (seen_at IS NULL OR seen_at < now() - interval '60 seconds')",
    )
    .bind(me)
    .execute(db)
    .await?;
    Ok(())
}

/// The account's friends, those playing first, with the server each plays on.
pub async fn friends(db: &PgPool, me: Uuid) -> sqlx::Result<Vec<FriendRow>> {
    sqlx::query_as::<_, FriendRow>(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL_SQL} AS avatar_url, \
             (p.user_id IS NOT NULL OR coalesce(u.seen_at > now() - interval '{ONLINE_FOR}', false)) AS online, \
             (p.user_id IS NOT NULL) AS playing, \
             CASE WHEN s.listed THEN s.id END AS server_id, \
             CASE WHEN s.listed THEN s.name END AS server_name, \
             CASE WHEN s.listed THEN s.pictures -> 'icon' ->> 'tag' END AS server_icon \
         FROM friendships f \
         JOIN users u ON u.id = CASE WHEN f.requester_id = $1 THEN f.addressee_id ELSE f.requester_id END \
         LEFT JOIN server_presence p ON p.user_id = u.id AND p.seen_at > now() - interval '90 seconds' \
             AND EXISTS (SELECT 1 FROM server_leases l WHERE l.server_id = p.server_id AND l.expires_at > now()) \
         LEFT JOIN servers s ON s.id = p.server_id \
         WHERE (f.requester_id = $1 OR f.addressee_id = $1) AND f.accepted_at IS NOT NULL AND u.disabled_at IS NULL \
         ORDER BY (p.user_id IS NULL), lower(u.nickname), u.username"
    ))
    .bind(me)
    .fetch_all(db)
    .await
}

/// The people on the account's other lists, each with its list: `incoming` (asking to be
/// friends with the account), `outgoing` (the account asked them), `blocked` (the account blocked
/// them); each list by nickname.
pub async fn others(db: &PgPool, me: Uuid) -> sqlx::Result<Vec<(String, Person)>> {
    let rows = sqlx::query_as::<_, (String, Uuid, String, String, Option<String>)>(&format!(
        "SELECT o.list, u.id, u.username::text, u.nickname, {AVATAR_URL_SQL} \
         FROM (SELECT 'incoming' AS list, requester_id AS id FROM friendships \
                   WHERE addressee_id = $1 AND accepted_at IS NULL \
               UNION ALL SELECT 'outgoing', addressee_id FROM friendships \
                   WHERE requester_id = $1 AND accepted_at IS NULL \
               UNION ALL SELECT 'blocked', blocked_id FROM blocks WHERE blocker_id = $1) o \
         JOIN users u ON u.id = o.id \
         WHERE u.disabled_at IS NULL ORDER BY o.list, lower(u.nickname)"
    ))
    .bind(me)
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(list, id, username, nickname, avatar_url)| {
            let person = Person {
                id,
                username,
                nickname,
                avatar_url,
            };
            (list, person)
        })
        .collect())
}

/// An enabled account by username, and whether it takes friend requests.
pub async fn by_username(db: &PgPool, username: &str) -> sqlx::Result<Option<(Uuid, bool)>> {
    sqlx::query_as(
        "SELECT id, friend_requests = 'everyone' FROM users WHERE username = $1 AND disabled_at IS NULL",
    )
    .bind(username)
    .fetch_optional(db)
    .await
}

/// Both people's rows, in a fixed order, so two requests at once cannot pass each other.
pub async fn lock_pair(db: &mut PgConnection, first: Uuid, second: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT id FROM users WHERE id = ANY($1) ORDER BY id FOR UPDATE")
        .bind([first, second])
        .execute(db)
        .await?;
    Ok(())
}

/// Whether `me` blocked `them`, and whether `them` blocked `me`.
pub async fn blocks(db: &mut PgConnection, me: Uuid, them: Uuid) -> sqlx::Result<(bool, bool)> {
    sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $1 AND blocked_id = $2), \
                EXISTS (SELECT 1 FROM blocks WHERE blocker_id = $2 AND blocked_id = $1)",
    )
    .bind(me)
    .bind(them)
    .fetch_one(db)
    .await
}

/// The friendship between the two, if any: who asked, and whether it was accepted.
pub async fn between(
    db: &mut PgConnection,
    me: Uuid,
    them: Uuid,
) -> sqlx::Result<Option<(Uuid, bool)>> {
    sqlx::query_as(
        "SELECT requester_id, accepted_at IS NOT NULL FROM friendships \
         WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)",
    )
    .bind(me)
    .bind(them)
    .fetch_optional(db)
    .await
}

/// Accepts `requester`'s request to `addressee`; whether there was one open.
pub async fn accept(db: &mut PgConnection, requester: Uuid, addressee: Uuid) -> sqlx::Result<bool> {
    let accepted = sqlx::query(
        "UPDATE friendships SET accepted_at = now() WHERE requester_id = $1 AND addressee_id = $2 AND accepted_at IS NULL",
    )
    .bind(requester)
    .bind(addressee)
    .execute(db)
    .await?
    .rows_affected();
    Ok(accepted > 0)
}

/// Friends and requests sent.
pub async fn count(db: &mut PgConnection, me: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "SELECT count(*) FROM friendships WHERE requester_id = $1 OR (addressee_id = $1 AND accepted_at IS NOT NULL)",
    )
    .bind(me)
    .fetch_one(db)
    .await
}

pub async fn insert_request(db: &mut PgConnection, me: Uuid, them: Uuid) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO friendships (requester_id, addressee_id) VALUES ($1, $2)")
        .bind(me)
        .bind(them)
        .execute(db)
        .await?;
    Ok(())
}

/// Whatever is between the two: a friendship or a request either way.
pub async fn remove(db: &mut PgConnection, me: Uuid, them: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM friendships WHERE (requester_id = $1 AND addressee_id = $2) OR (requester_id = $2 AND addressee_id = $1)",
    )
    .bind(me)
    .bind(them)
    .execute(db)
    .await?;
    Ok(())
}

/// Ends what is between the two and blocks `them`; false when there is no such account.
pub async fn block(db: &PgPool, me: Uuid, them: Uuid) -> sqlx::Result<bool> {
    let mut tx = db.begin().await?;
    let exists: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
        .bind(them)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Ok(false);
    }
    remove(&mut tx, me, them).await?;
    sqlx::query(
        "INSERT INTO blocks (blocker_id, blocked_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
    )
    .bind(me)
    .bind(them)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn unblock(db: &PgPool, me: Uuid, them: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM blocks WHERE blocker_id = $1 AND blocked_id = $2")
        .bind(me)
        .bind(them)
        .execute(db)
        .await?;
    Ok(())
}
