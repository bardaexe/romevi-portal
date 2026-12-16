// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Plans and the signed-in user's subscription: what they may use, and how much they use.
//! Payment is not wired yet; an admin assigns plans.

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/plans", get(list))
        .route("/subscription", get(subscription))
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub max_servers: Option<i32>,
    pub max_assets: Option<i32>,
    pub max_asset_bytes: Option<i64>,
    pub max_slots: Option<i32>,
    pub monthly_upvotes: i32,
    pub price_cents: i32,
}

const PLAN_COLUMNS: &str = "p.id, p.name, p.max_servers, p.max_assets, p.max_asset_bytes, p.max_slots, p.monthly_upvotes, p.price_cents";

async fn list(State(state): State<AppState>) -> ApiResult<Json<Vec<Plan>>> {
    Ok(Json(
        sqlx::query_as::<_, Plan>(&format!(
            "SELECT {PLAN_COLUMNS} FROM plans p WHERE p.public ORDER BY p.sort, p.price_cents"
        ))
        .fetch_all(&state.db)
        .await?,
    ))
}

/// The user's plan, locking the user's row until the transaction ends: two requests that both
/// check a limit and then create something run one after the other, so neither can slip past it.
pub async fn plan_for_update(tx: &mut PgConnection, user_id: Uuid) -> ApiResult<Plan> {
    Ok(sqlx::query_as::<_, Plan>(&format!(
        "SELECT {PLAN_COLUMNS} FROM users u JOIN plans p ON p.id = u.plan_id WHERE u.id = $1 FOR UPDATE OF u"
    ))
    .bind(user_id)
    .fetch_one(tx)
    .await?)
}

pub async fn plan_of(state: &AppState, user_id: Uuid) -> ApiResult<Plan> {
    Ok(sqlx::query_as::<_, Plan>(&format!(
        "SELECT {PLAN_COLUMNS} FROM users u JOIN plans p ON p.id = u.plan_id WHERE u.id = $1"
    ))
    .bind(user_id)
    .fetch_one(&state.db)
    .await?)
}

pub fn within(limit: Option<i32>, used: i64, what: &str) -> ApiResult<()> {
    match limit {
        Some(max) if used >= i64::from(max) => Err(ApiError::PlanLimit(format!(
            "your plan allows {max} {what}; upgrade or remove one first"
        ))),
        _ => Ok(()),
    }
}

#[derive(Serialize)]
struct Usage {
    servers: i64,
    assets: i64,
    asset_bytes: i64,
    online_servers: i64,
}

#[derive(Serialize)]
struct Subscription {
    plan: Plan,
    usage: Usage,
}

async fn subscription(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Subscription>> {
    let plan = plan_of(&state, user.id).await?;
    let (servers, assets, asset_bytes, online_servers): (i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM servers WHERE owner_id = $1), \
                (SELECT count(*) FROM assets WHERE owner_id = $1), \
                (SELECT coalesce(sum(v.size), 0)::bigint FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.owner_id = $1), \
                (SELECT count(*) FROM servers s JOIN server_leases l ON l.server_id = s.id WHERE s.owner_id = $1 AND l.expires_at > now())",
    )
    .bind(user.id)
    .fetch_one(&state.db)
    .await?;
    Ok(Json(Subscription {
        plan,
        usage: Usage {
            servers,
            assets,
            asset_bytes,
            online_servers,
        },
    }))
}
