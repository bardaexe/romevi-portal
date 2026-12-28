// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server mods that are blocked everywhere: the staff's entries, the signed list that launchers,
//! game servers and the mod read, and the reports that lead to an entry. An entry names a file by
//! its SHA-256, or a mod by where it comes from, in every version.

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

/// `/public/mod-blocks`: the signed list.
pub fn public_routes() -> Router<AppState> {
    Router::new().route("/mod-blocks", get(list::published))
}

/// `/mods`: a signed-in person's report, and the staff's side.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/reports", post(routes::report::<Auth>))
        .route("/reports/staff", get(routes::reports))
        .route("/reports/{id}/close", post(routes::close_report))
        .route("/blocks", get(routes::blocks).post(routes::block))
        .route("/blocks/{id}/lift", post(routes::lift))
}

/// `POST /launcher/mod-reports`: as `POST /mods/reports`, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/mod-reports", post(routes::report::<LauncherAuth>))
}
