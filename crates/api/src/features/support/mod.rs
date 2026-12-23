// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Support tickets: users open and answer their own; staff (support or admin role) see all.
//! The launcher's problem reports arrive as tickets too ([`open_ticket`]), and the launcher
//! has the player's tickets under `/launcher/support` ([`launcher_routes`]).

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::identity::{Auth, LauncherAuth};
use crate::state::AppState;

pub use routes::open_ticket;

/// `/support`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/tickets",
            get(routes::mine::<Auth>).post(routes::open::<Auth>),
        )
        .route("/tickets/{id}", get(routes::one::<Auth>))
        .route("/tickets/{id}/messages", post(routes::reply::<Auth>))
        .route("/tickets/{id}/close", post(routes::close::<Auth>))
        .route("/staff/tickets", get(routes::staff_list))
}

/// `/launcher/support`: the player's own tickets, with the launcher's token. Staff answer other
/// people's on the portal only.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/tickets",
            get(routes::mine::<LauncherAuth>).post(routes::open::<LauncherAuth>),
        )
        .route("/tickets/{id}", get(routes::one::<LauncherAuth>))
        .route(
            "/tickets/{id}/messages",
            post(routes::reply::<LauncherAuth>),
        )
        .route("/tickets/{id}/close", post(routes::close::<LauncherAuth>))
}
