// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The report handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::model::{NewReport, StaffQuery, StaffReport, Target};
use super::store;
use crate::identity::{Asker, Auth, User, audit, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::validate;
use crate::state::AppState;

/// The most characters in a report's details.
const DETAILS_MAX: usize = 1000;

pub async fn report<Who: Asker>(
    State(state): State<AppState>,
    ip: ClientIp,
    who: Who,
    Json(body): Json<NewReport>,
) -> ApiResult<StatusCode> {
    let me = who.user();
    check(&state.limits.reports, &me.id)?;
    let reasons = body.kind.reasons();
    if !reasons.contains(&body.reason.as_str()) {
        return Err(ApiError::bad(
            "invalid_reason",
            format!("the reason is one of {}", reasons.join(", ")),
        ));
    }
    let details = validate::text(&body.details, "invalid_details", 0, DETAILS_MAX)?;
    if matches!(body.kind, Target::Player) && body.target == me.id {
        return Err(ApiError::bad("self", "that is you"));
    }
    if !store::target_exists(&state.db, body.kind, body.target).await? {
        return Err(ApiError::NotFound);
    }
    let report = store::NewReport {
        reporter: me.id,
        kind: body.kind,
        target: body.target,
        reason: &body.reason,
        details: &details,
    };
    store::insert(&state.db, report).await?;
    let detail = json!({ body.kind.column(): body.target, "reason": body.reason });
    audit(&state, Some(me.id), Some(ip), "report.sent", detail).await;
    Ok(StatusCode::ACCEPTED)
}

fn require_staff(user: &User) -> ApiResult<()> {
    if user.has_role(role::SUPPORT) {
        Ok(())
    } else {
        Err(ApiError::Forbidden("staff only"))
    }
}

pub async fn staff_list(
    State(state): State<AppState>,
    Auth(me): Auth,
    Query(query): Query<StaffQuery>,
) -> ApiResult<Json<Vec<StaffReport>>> {
    require_staff(&me)?;
    Ok(Json(store::queue(&state.db, query.closed).await?))
}

pub async fn close(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(me): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    require_staff(&me)?;
    if !store::close(&state.db, id, me.id).await? {
        return Err(ApiError::NotFound);
    }
    let detail = json!({ "report_id": id });
    audit(&state, Some(me.id), Some(ip), "report.closed", detail).await;
    Ok(StatusCode::NO_CONTENT)
}
