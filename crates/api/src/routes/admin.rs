// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Administration: find users, change their roles and plan, disable them; edit plans.
//! Admin role only. Every change is in the audit log.

use axum::extract::{Path, Query, State};
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::routes::plans::Plan;
use crate::session::{self, Auth, role};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(users))
        .route("/users/{id}", patch(update_user))
        .route("/plans/{id}", put(upsert_plan))
}

#[derive(Serialize, sqlx::FromRow)]
struct AdminUser {
    id: Uuid,
    username: String,
    email: Option<String>,
    nickname: String,
    roles: Vec<String>,
    plan_id: String,
    disabled: bool,
    servers: i64,
    avatar_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Deserialize)]
struct UserQuery {
    q: Option<String>,
    #[serde(default)]
    offset: i64,
}

async fn users(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Query(q): Query<UserQuery>,
) -> ApiResult<Json<Vec<AdminUser>>> {
    admin.require_role(role::ADMIN)?;
    let pattern =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| {
                format!(
                    "%{}%",
                    s.replace('\\', "\\\\")
                        .replace('%', "\\%")
                        .replace('_', "\\_")
                )
            });
    Ok(Json(
        sqlx::query_as::<_, AdminUser>(
            "SELECT u.id, u.username::text AS username, u.email::text AS email, u.nickname, u.roles, u.plan_id, \
             u.disabled_at IS NOT NULL AS disabled, (SELECT count(*) FROM servers s WHERE s.owner_id = u.id) AS servers, \
             CASE WHEN u.avatar IS NULL THEN NULL ELSE '/api/v1/public/avatars/' || u.id::text || '/' || u.avatar END AS avatar_url, u.created_at \
             FROM users u WHERE $1::text IS NULL OR u.username::text ILIKE $1 OR u.email::text ILIKE $1 OR u.nickname ILIKE $1 \
             ORDER BY u.created_at DESC LIMIT 100 OFFSET $2",
        )
        .bind(pattern)
        .bind(q.offset.max(0))
        .fetch_all(&state.db)
        .await?,
    ))
}

#[derive(Deserialize)]
struct UserPatch {
    roles: Option<Vec<String>>,
    plan_id: Option<String>,
    disabled: Option<bool>,
    /// Takes the profile picture down.
    #[serde(default)]
    remove_avatar: bool,
}

async fn update_user(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(admin): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<UserPatch>,
) -> ApiResult<Json<serde_json::Value>> {
    admin.require_role(role::ADMIN)?;
    if let Some(roles) = &body.roles {
        if roles.iter().any(|r| !role::ALL.contains(&r.as_str())) {
            return Err(ApiError::bad(
                "invalid_roles",
                "roles are developer, support and admin",
            ));
        }
        if id == admin.id && !roles.iter().any(|r| r == role::ADMIN) {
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
    let mut tx = state.db.begin().await?;
    let removed_avatar: Option<String> = if body.remove_avatar {
        sqlx::query_scalar(
            "WITH old AS (SELECT avatar FROM users WHERE id = $1 FOR UPDATE) \
             UPDATE users SET avatar = NULL WHERE id = $1 RETURNING (SELECT avatar FROM old)",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .flatten()
    } else {
        None
    };
    let changed = sqlx::query(
        "UPDATE users SET roles = coalesce($2, roles), plan_id = coalesce($3, plan_id), \
         disabled_at = CASE WHEN $4::bool IS NULL THEN disabled_at WHEN $4 THEN coalesce(disabled_at, now()) ELSE NULL END, \
         updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(&body.roles)
    .bind(&body.plan_id)
    .bind(body.disabled)
    .execute(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_foreign_key_violation() => ApiError::bad("invalid_plan", "no such plan"),
        _ => e.into(),
    })?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    if body.disabled == Some(true) {
        sqlx::query("DELETE FROM sessions WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM server_leases l USING servers s WHERE l.server_id = s.id AND s.owner_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    crate::routes::account::forget_avatar(&state, id, removed_avatar);
    state.server_list.invalidate().await;
    session::audit(
        &state,
        Some(admin.id),
        Some(ip),
        "admin.user_updated",
        json!({ "user_id": id, "roles": body.roles, "plan_id": body.plan_id, "disabled": body.disabled, "remove_avatar": body.remove_avatar }),
    )
    .await;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize)]
struct PlanBody {
    name: String,
    max_servers: Option<i32>,
    max_assets: Option<i32>,
    max_asset_bytes: Option<i64>,
    max_slots: Option<i32>,
    #[serde(default)]
    monthly_upvotes: i32,
    #[serde(default)]
    price_cents: i32,
    #[serde(default = "yes")]
    public: bool,
    #[serde(default)]
    sort: i32,
}

fn yes() -> bool {
    true
}

async fn upsert_plan(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(admin): Auth,
    Path(id): Path<String>,
    Json(b): Json<PlanBody>,
) -> ApiResult<Json<Plan>> {
    admin.require_role(role::ADMIN)?;
    let plan = sqlx::query_as::<_, Plan>(
        "INSERT INTO plans AS p (id, name, max_servers, max_assets, max_asset_bytes, max_slots, monthly_upvotes, price_cents, public, sort) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, max_servers = EXCLUDED.max_servers, max_assets = EXCLUDED.max_assets, \
         max_asset_bytes = EXCLUDED.max_asset_bytes, max_slots = EXCLUDED.max_slots, monthly_upvotes = EXCLUDED.monthly_upvotes, \
         price_cents = EXCLUDED.price_cents, public = EXCLUDED.public, sort = EXCLUDED.sort \
         RETURNING p.id, p.name, p.max_servers, p.max_assets, p.max_asset_bytes, p.max_slots, p.monthly_upvotes, p.price_cents",
    )
    .bind(&id)
    .bind(b.name.trim())
    .bind(b.max_servers)
    .bind(b.max_assets)
    .bind(b.max_asset_bytes)
    .bind(b.max_slots)
    .bind(b.monthly_upvotes)
    .bind(b.price_cents)
    .bind(b.public)
    .bind(b.sort)
    .fetch_one(&state.db)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_check_violation() => ApiError::bad("invalid_plan", "check the plan's id and limits"),
        _ => e.into(),
    })?;
    session::audit(
        &state,
        Some(admin.id),
        Some(ip),
        "admin.plan_saved",
        json!({ "plan_id": id }),
    )
    .await;
    Ok(Json(plan))
}
