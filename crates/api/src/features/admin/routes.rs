// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The admin handlers.

use axum::Json;
use axum::extract::{Path, Query, State};
use serde_json::json;
use uuid::Uuid;

use super::model::{AdminUser, PlanBody, UserPatch, UserQuery};
use super::store;
use crate::features::plans::Plan;
use crate::features::{accounts, listing};
use crate::identity::{Auth, User, audit, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::state::AppState;

/// `text` as an ILIKE pattern that matches it anywhere, its wildcards taken literally.
fn like(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|text| !text.is_empty())?;
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{escaped}%"))
}

pub async fn users(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Query(query): Query<UserQuery>,
) -> ApiResult<Json<Vec<AdminUser>>> {
    admin.require_role(role::ADMIN)?;
    let found = store::users(&state.db, like(query.q.as_deref()), query.offset.max(0)).await?;
    Ok(Json(found))
}

/// What an admin may not do to an account (or to themselves).
fn check_patch(admin: &User, id: Uuid, body: &UserPatch) -> ApiResult<()> {
    if let Some(roles) = &body.roles {
        if roles.iter().any(|role| !role::ALL.contains(&role.as_str())) {
            return Err(ApiError::bad(
                "invalid_roles",
                "roles are developer, support and admin",
            ));
        }
        if id == admin.id && !roles.iter().any(|role| role == role::ADMIN) {
            return Err(ApiError::bad(
                "invalid_roles",
                "you cannot remove your own admin role",
            ));
        }
    }
    if id == admin.id && body.disabled == Some(true) {
        return Err(ApiError::bad(
            "invalid_disable",
            "you cannot disable yourself",
        ));
    }
    Ok(())
}

fn no_such_plan(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(database_error) if database_error.is_foreign_key_violation() => {
            ApiError::bad("invalid_plan", "no such plan")
        }
        _ => error.into(),
    }
}

pub async fn update_user(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(admin): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<UserPatch>,
) -> ApiResult<Json<serde_json::Value>> {
    admin.require_role(role::ADMIN)?;
    check_patch(&admin, id, &body)?;
    let mut tx = state.db.begin().await?;
    let removed_avatar = match body.remove_avatar {
        true => store::take_avatar(&mut tx, id).await?,
        false => None,
    };
    if !store::update_user(&mut tx, id, &body)
        .await
        .map_err(no_such_plan)?
    {
        return Err(ApiError::NotFound);
    }
    if body.disabled == Some(true) {
        store::sign_out_everywhere(&mut tx, id).await?;
    }
    tx.commit().await?;
    accounts::forget_avatar(&state, id, removed_avatar);
    listing::changed(&state).await;
    let detail = json!({ "user_id": id, "roles": body.roles, "plan_id": body.plan_id, "disabled": body.disabled, "remove_avatar": body.remove_avatar });
    audit(
        &state,
        Some(admin.id),
        Some(ip),
        "admin.user_updated",
        detail,
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

pub async fn upsert_plan(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(admin): Auth,
    Path(id): Path<String>,
    Json(body): Json<PlanBody>,
) -> ApiResult<Json<Plan>> {
    admin.require_role(role::ADMIN)?;
    let plan = store::upsert_plan(&state.db, &id, &body)
        .await
        .map_err(|error| match &error {
            sqlx::Error::Database(database_error) if database_error.is_check_violation() => {
                ApiError::bad("invalid_plan", "check the plan's id and limits")
            }
            _ => error.into(),
        })?;
    let detail = json!({ "plan_id": id });
    audit(&state, Some(admin.id), Some(ip), "admin.plan_saved", detail).await;
    Ok(Json(plan))
}
