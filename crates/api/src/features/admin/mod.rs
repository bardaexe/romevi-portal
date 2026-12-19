// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Administration: find users, change their roles, disable them.
//! Admin role only. Every change is in the audit log.

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, patch};

use crate::state::AppState;

/// `/admin`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/users", get(routes::users))
        .route("/users/{id}", patch(routes::update_user))
}
