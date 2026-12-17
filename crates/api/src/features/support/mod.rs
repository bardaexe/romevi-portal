// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Support tickets: users open and answer their own; staff (support or admin role) see all.
//! The launcher's problem reports arrive as tickets too ([`open_ticket`]), and the launcher
//! reads the player's tickets and their answers under `/launcher/support` ([`launcher_routes`]).

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

pub use routes::open_ticket;

/// `/support`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/tickets", get(routes::mine).post(routes::open))
        .route("/tickets/{id}", get(routes::one))
        .route("/tickets/{id}/messages", post(routes::reply))
        .route("/tickets/{id}/close", post(routes::close))
        .route("/staff/tickets", get(routes::staff_list))
}

/// `/launcher/support`: the player's tickets, read with the launcher's token. Answering stays
/// on the portal's ticket page.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route("/tickets", get(routes::launcher_mine))
        .route("/tickets/{id}", get(routes::launcher_one))
}
