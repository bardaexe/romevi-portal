// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reports of players and servers, and the staff queue that reads them. A reporter has one open
//! report per target: reporting again while it is open changes nothing.

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

pub use store::CLEANUP;

/// `/reports`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(routes::report))
        .route("/staff", get(routes::staff_list))
        .route("/{id}/close", post(routes::close))
}
