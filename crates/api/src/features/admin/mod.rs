// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Administration: find users, change their roles and plan, disable them; edit plans.
//! Admin role only. Every change is in the audit log.

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, patch, put};

use crate::state::AppState;

/// `/admin`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(routes::users))
        .route("/users/{id}", patch(routes::update_user))
        .route("/plans/{id}", put(routes::upsert_plan))
}
