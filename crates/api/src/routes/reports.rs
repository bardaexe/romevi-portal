// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Reports of players and servers, and the staff queue that reads them. A reporter has one open
//! report per target: reporting again while it is open changes nothing.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identity::{Auth, User, audit, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

pub const PLAYER_REASONS: &[&str] = &[
    "cheating",
    "harassment",
    "hate",
    "scam",
    "name_or_picture",
    "other",
];
pub const SERVER_REASONS: &[&str] = &["inappropriate", "scam", "cheats", "impersonation", "other"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(report))
        .route("/staff", get(staff_list))
        .route("/{id}/close", post(close))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Target {
    Player,
    Server,
}

#[derive(Deserialize)]
struct NewReport {
    kind: Target,
    target: Uuid,
    reason: String,
    #[serde(default)]
    details: String,
}

async fn report(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Json(body): Json<NewReport>,
) -> ApiResult<StatusCode> {
    check(&state.limits.reports, &me.id)?;
    let reasons = match body.kind {
        Target::Player => PLAYER_REASONS,
        Target::Server => SERVER_REASONS,
    };
    if !reasons.contains(&body.reason.as_str()) {
        return Err(ApiError::bad(
            "invalid_reason",
            format!("the reason is one of {}", reasons.join(", ")),
        ));
    }
    let details = validate::text(&body.details, "invalid_details", 0, 1000)?;
    let (column, exists) = match body.kind {
        Target::Player => {
            if body.target == me.id {
                return Err(ApiError::bad("self", "that is you"));
            }
            (
                "target_user",
                "SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)",
            )
        }
        Target::Server => (
            "target_server",
            "SELECT EXISTS (SELECT 1 FROM servers WHERE id = $1 AND listed)",
        ),
    };
    let found: bool = sqlx::query_scalar(exists)
        .bind(body.target)
        .fetch_one(&state.db)
        .await?;
    if !found {
        return Err(ApiError::NotFound);
    }
    let id = Uuid::now_v7();
    sqlx::query(&format!(
        "INSERT INTO reports (id, reporter_id, {column}, reason, details) VALUES ($1, $2, $3, $4, $5) ON CONFLICT DO NOTHING"
    ))
    .bind(id)
    .bind(me.id)
    .bind(body.target)
    .bind(&body.reason)
    .bind(&details)
    .execute(&state.db)
    .await?;
    audit(
        &state,
        Some(me.id),
        Some(ip),
        "report.sent",
        json!({ column: body.target, "reason": body.reason }),
    )
    .await;
    Ok(StatusCode::ACCEPTED)
}

#[derive(Serialize, sqlx::FromRow)]
struct StaffReport {
    id: Uuid,
    reason: String,
    details: String,
    reporter: String,
    /// `player` or `server`.
    kind: String,
    target_id: Uuid,
    /// The player's username or the server's name.
    target_name: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    closed_at: Option<OffsetDateTime>,
}

#[derive(Deserialize)]
struct StaffQuery {
    #[serde(default)]
    closed: bool,
}

fn require_staff(user: &User) -> ApiResult<()> {
    if user.has_role(role::SUPPORT) {
        Ok(())
    } else {
        Err(ApiError::Forbidden("staff only"))
    }
}

async fn staff_list(
    State(state): State<AppState>,
    Auth(me): Auth,
    Query(q): Query<StaffQuery>,
) -> ApiResult<Json<Vec<StaffReport>>> {
    require_staff(&me)?;
    Ok(Json(
        sqlx::query_as::<_, StaffReport>(
            "SELECT r.id, r.reason, r.details, ru.username::text AS reporter, \
                 CASE WHEN r.target_user IS NOT NULL THEN 'player' ELSE 'server' END AS kind, \
                 coalesce(r.target_user, r.target_server) AS target_id, \
                 coalesce(tu.username::text, ts.name) AS target_name, r.created_at, r.closed_at \
             FROM reports r JOIN users ru ON ru.id = r.reporter_id \
             LEFT JOIN users tu ON tu.id = r.target_user LEFT JOIN servers ts ON ts.id = r.target_server \
             WHERE (r.closed_at IS NOT NULL) = $1 ORDER BY r.created_at DESC LIMIT 200",
        )
        .bind(q.closed)
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn close(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    require_staff(&me)?;
    let closed = sqlx::query(
        "UPDATE reports SET closed_at = now(), closed_by = $2 WHERE id = $1 AND closed_at IS NULL",
    )
    .bind(id)
    .bind(me.id)
    .execute(&state.db)
    .await?
    .rows_affected();
    if closed == 0 {
        return Err(ApiError::NotFound);
    }
    audit(
        &state,
        Some(me.id),
        Some(ip),
        "report.closed",
        json!({ "report_id": id }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
