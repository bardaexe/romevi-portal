// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Plans and the signed-in user's subscription: what they may use, and how much they use.
//! Payment is not wired yet; an admin assigns plans (`features::admin`).
//!
//! Other features check their limits here: [`plan_for_update`] inside the transaction that
//! creates something, then [`within`].

mod model;
mod store;

use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};

use crate::identity::Auth;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

pub use model::Plan;
use model::Subscription;
pub use store::{plan_for_update, plan_of};

/// `/plans` and `/subscription`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/plans", get(list))
        .route("/subscription", get(subscription))
}

/// Refused when `used` already reaches the plan's `limit` (None: no limit).
pub fn within(limit: Option<i32>, used: i64, what: &str) -> ApiResult<()> {
    match limit {
        Some(max) if used >= i64::from(max) => Err(ApiError::PlanLimit(format!(
            "your plan allows {max} {what}; upgrade or remove one first"
        ))),
        _ => Ok(()),
    }
}

async fn list(State(state): State<AppState>) -> ApiResult<Json<Vec<Plan>>> {
    Ok(Json(store::public(&state.db).await?))
}

async fn subscription(
    State(state): State<AppState>,
    Auth(user): Auth,
) -> ApiResult<Json<Subscription>> {
    let plan = store::plan_of(&state.db, user.id).await?;
    let usage = store::usage(&state.db, user.id).await?;
    Ok(Json(Subscription { plan, usage }))
}
