// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The ticket handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{NewTicket, Reply, StaffQuery, Ticket, TicketDetail};
use super::store;
use crate::identity::{Auth, LauncherAuth, User, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// A ticket subject's fewest characters.
const SUBJECT_MIN: usize = 3;
/// A ticket subject's most characters.
const SUBJECT_MAX: usize = 120;
/// The most characters in one message of a ticket.
const BODY_MAX: usize = 10_000;

const OPEN_LIMIT: i64 = 5;
const CATEGORIES: [&str; 6] = ["account", "billing", "server", "asset", "bug", "other"];

pub async fn mine(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Ticket>>> {
    Ok(Json(store::mine(&state.db, user.id).await?))
}

/// `GET /launcher/support/tickets`: the player's tickets, as `GET /support/tickets`.
pub async fn launcher_mine(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
) -> ApiResult<Json<Vec<Ticket>>> {
    Ok(Json(store::mine(&state.db, user.id).await?))
}

/// `GET /launcher/support/tickets/{id}`: one ticket with its messages, as
/// `GET /support/tickets/{id}`.
pub async fn launcher_one(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TicketDetail>> {
    Ok(Json(detail(&state, &user, id).await?))
}

pub async fn open(
    State(state): State<AppState>,
    Auth(user): Auth,
    Json(body): Json<NewTicket>,
) -> ApiResult<(StatusCode, Json<TicketDetail>)> {
    let id = open_ticket(&state, &user, &body.subject, &body.category, &body.body).await?;
    Ok((StatusCode::CREATED, Json(detail(&state, &user, id).await?)))
}

/// Opens a ticket with its first message; answers its id. Also how the launcher's problem
/// reports arrive.
pub async fn open_ticket(
    state: &AppState,
    user: &User,
    subject: &str,
    category: &str,
    body: &str,
) -> ApiResult<Uuid> {
    check(&state.limits.support, &user.id)?;
    let subject = validate::text(subject, "invalid_subject", SUBJECT_MIN, SUBJECT_MAX)?;
    let text = validate::text(body, "invalid_body", 1, BODY_MAX)?;
    if !CATEGORIES.contains(&category) {
        return Err(ApiError::bad("invalid_category", "pick a category"));
    }
    let mut tx = state.db.begin().await?;
    if store::lock_and_count_open(&mut tx, user.id).await? >= OPEN_LIMIT {
        return Err(ApiError::conflict(
            "too_many_tickets",
            "you have 5 open tickets; close one or wait for an answer",
        ));
    }
    let id = Uuid::now_v7();
    store::insert_ticket(&mut tx, id, user.id, &subject, category).await?;
    store::insert_message(&mut tx, id, user.id, false, &text).await?;
    tx.commit().await?;
    crate::features::chat::ticket_changed(state, id, user.id);
    Ok(id)
}

fn is_staff(user: &User) -> bool {
    user.has_role(role::SUPPORT)
}

async fn detail(state: &AppState, user: &User, id: Uuid) -> ApiResult<TicketDetail> {
    let staff = is_staff(user);
    let ticket = store::ticket(&state.db, id, user.id, staff)
        .await?
        .ok_or(ApiError::NotFound)?;
    let messages = store::messages(&state.db, id, staff).await?;
    Ok(TicketDetail { ticket, messages })
}

pub async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TicketDetail>> {
    Ok(Json(detail(&state, &user, id).await?))
}

pub async fn reply(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Reply>,
) -> ApiResult<Json<TicketDetail>> {
    check(&state.limits.support, &user.id)?;
    let text = validate::text(&body.body, "invalid_body", 1, BODY_MAX)?;
    let ticket = detail(&state, &user, id).await?.ticket;
    let owner = store::owner(&state.db, id).await?;
    // Staff answering someone else's ticket answers as staff.
    let as_staff = is_staff(&user) && owner != user.id;
    if ticket.status == "closed" && !as_staff {
        return Err(ApiError::conflict(
            "ticket_closed",
            "this ticket is closed; open a new one",
        ));
    }
    let mut tx = state.db.begin().await?;
    store::insert_message(&mut tx, id, user.id, as_staff, &text).await?;
    let status = if as_staff { "answered" } else { "open" };
    store::set_status(&mut tx, id, status).await?;
    tx.commit().await?;
    crate::features::chat::ticket_changed(&state, id, owner);
    Ok(Json(detail(&state, &user, id).await?))
}

pub async fn close(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TicketDetail>> {
    if !store::close(&state.db, id, user.id, is_staff(&user)).await? {
        return Err(ApiError::NotFound);
    }
    let owner = store::owner(&state.db, id).await?;
    crate::features::chat::ticket_changed(&state, id, owner);
    Ok(Json(detail(&state, &user, id).await?))
}

pub async fn staff_list(
    State(state): State<AppState>,
    Auth(user): Auth,
    Query(query): Query<StaffQuery>,
) -> ApiResult<Json<Vec<Ticket>>> {
    user.require_role(role::SUPPORT)?;
    Ok(Json(
        store::queue(&state.db, query.status, query.offset.max(0)).await?,
    ))
}
