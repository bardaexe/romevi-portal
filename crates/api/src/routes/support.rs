// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Support tickets: users open and answer their own; staff (support or admin role) see all.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identity::{Auth, User, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

const OPEN_LIMIT: i64 = 5;
const CATEGORIES: [&str; 6] = ["account", "billing", "server", "asset", "bug", "other"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tickets", get(mine).post(open))
        .route("/tickets/{id}", get(one))
        .route("/tickets/{id}/messages", post(reply))
        .route("/tickets/{id}/close", post(close))
        .route("/staff/tickets", get(staff_list))
}

#[derive(Serialize, sqlx::FromRow)]
struct Ticket {
    id: Uuid,
    number: i64,
    subject: String,
    category: String,
    status: String,
    username: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
}

const SELECT: &str = "SELECT t.id, t.number, t.subject, t.category, t.status, u.username::text AS username, t.created_at, t.updated_at \
    FROM tickets t JOIN users u ON u.id = t.user_id";

#[derive(Serialize, sqlx::FromRow)]
struct Message {
    id: Uuid,
    staff: bool,
    author: Option<String>,
    body: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Serialize)]
struct TicketDetail {
    #[serde(flatten)]
    ticket: Ticket,
    messages: Vec<Message>,
}

async fn mine(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Ticket>>> {
    Ok(Json(
        sqlx::query_as::<_, Ticket>(&format!(
            "{SELECT} WHERE t.user_id = $1 ORDER BY t.updated_at DESC LIMIT 200"
        ))
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}

#[derive(Deserialize)]
struct NewTicket {
    subject: String,
    category: String,
    body: String,
}

async fn open(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<NewTicket>,
) -> ApiResult<(StatusCode, Json<TicketDetail>)> {
    let id = open_ticket(&state, &user, &body.subject, &body.category, &body.body).await?;
    Ok((StatusCode::CREATED, Json(detail(&state, &user, id).await?)))
}

/// Opens a ticket with its first message; answers its id. Also how the launcher's problem
/// reports arrive (`routes::launcher`).
pub async fn open_ticket(
    state: &AppState,
    user: &User,
    subject: &str,
    category: &str,
    body: &str,
) -> ApiResult<Uuid> {
    check(&state.limits.support, &user.id)?;
    let subject = validate::text(subject, "invalid_subject", 3, 120)?;
    let text = validate::text(body, "invalid_body", 1, 10_000)?;
    if !CATEGORIES.contains(&category) {
        return Err(ApiError::bad("invalid_category", "pick a category"));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    let open: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM tickets WHERE user_id = $1 AND status <> 'closed'",
    )
    .bind(user.id)
    .fetch_one(&mut *tx)
    .await?;
    if open >= OPEN_LIMIT {
        return Err(ApiError::conflict(
            "too_many_tickets",
            "you have 5 open tickets; close one or wait for an answer",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO tickets (id, user_id, subject, category) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(user.id)
        .bind(&subject)
        .bind(category)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO ticket_messages (id, ticket_id, author_id, staff, body) VALUES ($1, $2, $3, false, $4)")
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(user.id)
        .bind(&text)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::chat::ticket_changed(state, id, user.id);
    Ok(id)
}

fn is_staff(user: &User) -> bool {
    user.has_role(role::SUPPORT)
}

async fn detail(state: &AppState, user: &User, id: Uuid) -> ApiResult<TicketDetail> {
    let ticket = sqlx::query_as::<_, Ticket>(&format!(
        "{SELECT} WHERE t.id = $1 AND (t.user_id = $2 OR $3)"
    ))
    .bind(id)
    .bind(user.id)
    .bind(is_staff(user))
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    // Staff names are not shown to users: replies come from "ROME VI Support".
    let messages = sqlx::query_as::<_, Message>(
        "SELECT m.id, m.staff, CASE WHEN m.staff AND NOT $2 THEN NULL ELSE u.username::text END AS author, m.body, m.created_at \
         FROM ticket_messages m LEFT JOIN users u ON u.id = m.author_id WHERE m.ticket_id = $1 ORDER BY m.created_at",
    )
    .bind(id)
    .bind(is_staff(user))
    .fetch_all(&state.db)
    .await?;
    Ok(TicketDetail { ticket, messages })
}

async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TicketDetail>> {
    Ok(Json(detail(&state, &user, id).await?))
}

#[derive(Deserialize)]
struct Reply {
    body: String,
}

async fn reply(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Reply>,
) -> ApiResult<Json<TicketDetail>> {
    check(&state.limits.support, &user.id)?;
    let text = validate::text(&body.body, "invalid_body", 1, 10_000)?;
    let ticket = detail(&state, &user, id).await?.ticket;
    let owner = sqlx::query_scalar::<_, Uuid>("SELECT user_id FROM tickets WHERE id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    // Staff answering someone else's ticket answers as staff.
    let as_staff = is_staff(&user) && owner != user.id;
    if ticket.status == "closed" && !as_staff {
        return Err(ApiError::conflict(
            "ticket_closed",
            "this ticket is closed; open a new one",
        ));
    }
    let mut tx = state.db.begin().await?;
    sqlx::query("INSERT INTO ticket_messages (id, ticket_id, author_id, staff, body) VALUES ($1, $2, $3, $4, $5)")
        .bind(Uuid::now_v7())
        .bind(id)
        .bind(user.id)
        .bind(as_staff)
        .bind(&text)
        .execute(&mut *tx)
        .await?;
    sqlx::query("UPDATE tickets SET status = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(if as_staff { "answered" } else { "open" })
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    crate::chat::ticket_changed(&state, id, owner);
    Ok(Json(detail(&state, &user, id).await?))
}

async fn close(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TicketDetail>> {
    let changed = sqlx::query("UPDATE tickets SET status = 'closed', updated_at = now() WHERE id = $1 AND (user_id = $2 OR $3)")
        .bind(id)
        .bind(user.id)
        .bind(is_staff(&user))
        .execute(&state.db)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    let owner = sqlx::query_scalar::<_, Uuid>("SELECT user_id FROM tickets WHERE id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    crate::chat::ticket_changed(&state, id, owner);
    Ok(Json(detail(&state, &user, id).await?))
}

#[derive(Deserialize)]
struct StaffQuery {
    status: Option<String>,
    #[serde(default)]
    offset: i64,
}

async fn staff_list(
    State(state): State<AppState>,
    Auth(user): Auth,
    Query(q): Query<StaffQuery>,
) -> ApiResult<Json<Vec<Ticket>>> {
    user.require_role(role::SUPPORT)?;
    Ok(Json(
        sqlx::query_as::<_, Ticket>(&format!(
            "{SELECT} WHERE ($1::text IS NULL OR t.status = $1) ORDER BY (t.status = 'open') DESC, t.updated_at LIMIT 100 OFFSET $2"
        ))
        .bind(q.status)
        .bind(q.offset.max(0))
        .fetch_all(&state.db)
        .await?,
    ))
}
