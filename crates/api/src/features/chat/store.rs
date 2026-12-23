// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The conversations' SQL: who is in which conversation, and who may write to whom. The messages
//! themselves are in Stream.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Conversation, Standing};
use crate::features::friends::Person;
use crate::identity::user::AVATAR_URL_SQL;

/// Id, nickname and profile picture tag of each of these people.
pub async fn people(
    db: &PgPool,
    ids: &[Uuid],
) -> sqlx::Result<Vec<(Uuid, String, Option<String>)>> {
    sqlx::query_as("SELECT id, nickname, avatar FROM users WHERE id = ANY($1)")
        .bind(ids)
        .fetch_all(db)
        .await
}

/// The support staff (at most 200).
pub async fn staff(db: &PgPool) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT id FROM users WHERE roles && ARRAY['support', 'admin']::text[] AND disabled_at IS NULL LIMIT 200",
    )
    .fetch_all(db)
    .await
}

/// How `me` stands with each of `them`. Someone unknown or disabled is missing from the answer.
pub async fn standing(db: &PgPool, me: Uuid, them: &[Uuid]) -> sqlx::Result<Vec<Standing>> {
    sqlx::query_as::<_, Standing>(
        "SELECT u.id, u.nickname, \
             EXISTS (SELECT 1 FROM friendships f WHERE f.accepted_at IS NOT NULL AND \
                 ((f.requester_id = $1 AND f.addressee_id = u.id) OR (f.requester_id = u.id AND f.addressee_id = $1))) AS friends, \
             EXISTS (SELECT 1 FROM blocks b WHERE \
                 (b.blocker_id = $1 AND b.blocked_id = u.id) OR (b.blocker_id = u.id AND b.blocked_id = $1)) AS blocked, \
             (u.messages <> 'nobody') AS open \
         FROM users u WHERE u.id = ANY($2) AND u.disabled_at IS NULL",
    )
    .bind(me)
    .bind(them)
    .fetch_all(db)
    .await
}

/// Makes the pair's direct conversation; None when it exists (a second request at once waits
/// here for the first).
pub async fn insert_direct(
    db: &mut PgConnection,
    id: Uuid,
    pair: &str,
) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "INSERT INTO conversations (id, kind, pair) VALUES ($1, 'direct', $2) ON CONFLICT (pair) DO NOTHING RETURNING id",
    )
    .bind(id)
    .bind(pair)
    .fetch_optional(db)
    .await
}

pub async fn direct_of(db: &mut PgConnection, pair: &str) -> sqlx::Result<Uuid> {
    sqlx::query_scalar("SELECT id FROM conversations WHERE pair = $1")
        .bind(pair)
        .fetch_one(db)
        .await
}

pub async fn insert_group(
    db: &mut PgConnection,
    id: Uuid,
    name: &str,
    owner: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO conversations (id, kind, name, owner_id) VALUES ($1, 'group', $2, $3)",
    )
    .bind(id)
    .bind(name)
    .bind(owner)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn add_members(db: &mut PgConnection, id: Uuid, people: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO conversation_members (conversation_id, user_id) SELECT $1, unnest($2::uuid[]) ON CONFLICT DO NOTHING",
    )
    .bind(id)
    .bind(people)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn owned_groups(db: &PgPool, owner: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM conversations WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(db)
        .await
}

/// A conversation `me` is in.
pub async fn member_of(db: &PgPool, me: Uuid, id: Uuid) -> sqlx::Result<Option<Conversation>> {
    sqlx::query_as::<_, Conversation>(
        "SELECT c.id, c.kind, c.name, c.owner_id FROM conversations c \
         JOIN conversation_members m ON m.conversation_id = c.id AND m.user_id = $2 WHERE c.id = $1",
    )
    .bind(id)
    .bind(me)
    .fetch_optional(db)
    .await
}

/// The members, first joined first.
pub async fn members(db: &PgPool, id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar(
        "SELECT user_id FROM conversation_members WHERE conversation_id = $1 ORDER BY joined_at, user_id",
    )
    .bind(id)
    .fetch_all(db)
    .await
}

/// The members as people, first joined first.
pub async fn member_people(db: &PgPool, id: Uuid) -> sqlx::Result<Vec<Person>> {
    sqlx::query_as::<_, Person>(&format!(
        "SELECT u.id, u.username::text AS username, u.nickname, {AVATAR_URL_SQL} AS avatar_url \
         FROM conversation_members m JOIN users u ON u.id = m.user_id \
         WHERE m.conversation_id = $1 ORDER BY m.joined_at, u.id"
    ))
    .bind(id)
    .fetch_all(db)
    .await
}

pub async fn rename(db: &PgPool, id: Uuid, name: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE conversations SET name = $2 WHERE id = $1")
        .bind(id)
        .bind(name)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn delete(db: &PgPool, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM conversations WHERE id = $1")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

/// `user` leaves; `heir` owns the group from now on, when given.
pub async fn leave(db: &PgPool, id: Uuid, user: Uuid, heir: Option<Uuid>) -> sqlx::Result<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM conversation_members WHERE conversation_id = $1 AND user_id = $2")
        .bind(id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    if let Some(heir) = heir {
        sqlx::query("UPDATE conversations SET owner_id = $2 WHERE id = $1")
            .bind(id)
            .bind(heir)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// The conversations an account is in, each with whether it goes with the account (direct, or a
/// group it owns) or the account only leaves it.
pub async fn conversations_of(db: &PgPool, me: Uuid) -> sqlx::Result<Vec<(Uuid, bool)>> {
    sqlx::query_as(
        "SELECT c.id, (c.kind = 'direct' OR c.owner_id = $1) FROM conversations c \
         JOIN conversation_members m ON m.conversation_id = c.id AND m.user_id = $1",
    )
    .bind(me)
    .fetch_all(db)
    .await
}

/// Whether `me` is in any conversation: the launcher's list skips Stream when not.
pub async fn in_any(db: &PgPool, me: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM conversation_members WHERE user_id = $1)")
        .bind(me)
        .fetch_one(db)
        .await
}

/// Announces `text` on `channel` to every instance (`super::live`); nothing is kept.
pub async fn announce(db: &PgPool, channel: &str, text: &str) -> sqlx::Result<()> {
    sqlx::query("SELECT pg_notify($1, $2)")
        .bind(channel)
        .bind(text)
        .execute(db)
        .await?;
    Ok(())
}
