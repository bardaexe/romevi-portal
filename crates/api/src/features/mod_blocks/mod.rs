// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server mods that are blocked everywhere: the staff's entries, the signed list that launchers,
//! game servers and the mod read, and the reports that lead to an entry. An entry names a file by
//! its SHA-256, a mod by its page (every version), a creator, or a whole source. The list also carries
//! how players sign in at a source, so that can be switched on and off without a new launcher.

mod list;
mod model;
mod names;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::identity::{Auth, LauncherAuth};
use crate::state::AppState;

pub use list::Cache;
pub use store::CLEANUP;

/// `/mods`: the signed list for everyone, a signed-in person's report, and the staff's side.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/blocked", get(list::published))
        .route("/reports", post(routes::report::<Auth>))
        .route("/reports/staff", get(routes::reports))
        .route("/reports/{id}/close", post(routes::close_report))
        .route("/blocks", get(routes::blocks).post(routes::block))
        .route("/blocks/{id}/lift", post(routes::lift))
        .route(
            "/vicemods",
            get(routes::vicemods).put(routes::switch_vicemods),
        )
        .route(
            "/sign-in",
            get(routes::sign_in)
                .put(routes::set_sign_in)
                .delete(routes::clear_sign_in),
        )
}

/// `POST /launcher/mod-reports`: as `POST /mods/reports`, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/mod-reports", post(routes::report::<LauncherAuth>))
}
