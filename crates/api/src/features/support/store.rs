// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The tickets' SQL.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Message, Ticket};

const SELECT: &str = "SELECT t.id, t.number, t.subject, t.category, t.status, u.username::text AS username, t.created_at, t.updated_at \
    FROM tickets t JOIN users u ON u.id = t.user_id";

pub async fn mine(db: &PgPool, user: Uuid) -> sqlx::Result<Vec<Ticket>> {
    sqlx::query_as::<_, Ticket>(&format!(
        "{SELECT} WHERE t.user_id = $1 ORDER BY t.updated_at DESC LIMIT 200"
    ))
    .bind(user)
    .fetch_all(db)
    .await
}

/// Locks the user's row (so two tickets at once cannot pass the limit) and counts their open
/// tickets.
pub async fn lock_and_count_open(db: &mut PgConnection, user: Uuid) -> sqlx::Result<i64> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user)
        .execute(&mut *db)
        .await?;
    sqlx::query_scalar("SELECT count(*) FROM tickets WHERE user_id = $1 AND status <> 'closed'")
        .bind(user)
        .fetch_one(db)
        .await
}

pub async fn insert_ticket(
    db: &mut PgConnection,
    id: Uuid,
    user: Uuid,
    subject: &str,
    category: &str,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO tickets (id, user_id, subject, category) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(user)
        .bind(subject)
        .bind(category)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn insert_message(
    db: &mut PgConnection,
    ticket: Uuid,
    author: Uuid,
    staff: bool,
    body: &str,
) -> sqlx::Result<()> {
    sqlx::query("INSERT INTO ticket_messages (id, ticket_id, author_id, staff, body) VALUES ($1, $2, $3, $4, $5)")
        .bind(Uuid::now_v7())
        .bind(ticket)
        .bind(author)
        .bind(staff)
        .bind(body)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn set_status(db: &mut PgConnection, id: Uuid, status: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE tickets SET status = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(status)
        .execute(db)
        .await?;
    Ok(())
}

/// The ticket, when `user` owns it or `staff` is set.
pub async fn ticket(
    db: &PgPool,
    id: Uuid,
    user: Uuid,
    staff: bool,
) -> sqlx::Result<Option<Ticket>> {
    sqlx::query_as::<_, Ticket>(&format!(
        "{SELECT} WHERE t.id = $1 AND (t.user_id = $2 OR $3)"
    ))
    .bind(id)
    .bind(user)
    .bind(staff)
    .fetch_optional(db)
    .await
}

/// The ticket's messages, oldest first. Staff names show only to staff: replies come from
/// "ROME VI Support".
pub async fn messages(db: &PgPool, ticket: Uuid, staff: bool) -> sqlx::Result<Vec<Message>> {
    sqlx::query_as::<_, Message>(
        "SELECT m.id, m.staff, CASE WHEN m.staff AND NOT $2 THEN NULL ELSE u.username::text END AS author, m.body, m.created_at \
         FROM ticket_messages m LEFT JOIN users u ON u.id = m.author_id WHERE m.ticket_id = $1 ORDER BY m.created_at",
    )
    .bind(ticket)
    .bind(staff)
    .fetch_all(db)
    .await
}

pub async fn owner(db: &PgPool, id: Uuid) -> sqlx::Result<Uuid> {
    sqlx::query_scalar::<_, Uuid>("SELECT user_id FROM tickets WHERE id = $1")
        .bind(id)
        .fetch_one(db)
        .await
}

/// Closes the ticket when `user` owns it or `staff` is set; whether it did.
pub async fn close(db: &PgPool, id: Uuid, user: Uuid, staff: bool) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE tickets SET status = 'closed', updated_at = now() WHERE id = $1 AND (user_id = $2 OR $3)",
    )
    .bind(id)
    .bind(user)
    .bind(staff)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// Open tickets first, then the longest waiting.
pub async fn queue(db: &PgPool, status: Option<String>, offset: i64) -> sqlx::Result<Vec<Ticket>> {
    sqlx::query_as::<_, Ticket>(&format!(
        "{SELECT} WHERE ($1::text IS NULL OR t.status = $1) ORDER BY (t.status = 'open') DESC, t.updated_at LIMIT 100 OFFSET $2"
    ))
    .bind(status)
    .bind(offset)
    .fetch_all(db)
    .await
}
