// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reports of players and servers, and the staff queue that reads them. A reporter has one open
//! report per target: reporting again while it is open changes nothing.

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::identity::{Auth, LauncherAuth};
use crate::state::AppState;

pub use store::CLEANUP;

/// `/reports`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(routes::report::<Auth>))
        .route("/staff", get(routes::staff_list))
        .route("/{id}/close", post(routes::close))
}

/// `POST /launcher/player-reports`: as `POST /reports`, with the launcher's token
/// (`/launcher/reports` is where the launcher sends its problem reports).
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/player-reports", post(routes::report::<LauncherAuth>))
}
