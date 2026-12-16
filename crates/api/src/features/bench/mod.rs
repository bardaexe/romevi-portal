// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The community benchmark: one measured play session per submission (`bench-v2`), sent by the
//! launcher for a signed-in account, and the public aggregate built from everyone's.
//!
//! The payload checks ([`payload`]), the GPU naming ([`gpu`]) and the aggregate ([`aggregate`])
//! need no database; the handlers keep and read the contributions. The rules are written out in
//! `docs/bench.md`.

pub mod aggregate;
mod cache;
pub mod gpu;
mod model;
pub mod payload;
mod routes;
mod stats;
mod store;

use axum::Router;
use axum::routing::{get, post, put};

use crate::platform::http::csrf::Exempt;
use crate::state::AppState;

pub use cache::Cache;

/// The launcher sends its benchmark runs with its token.
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Launcher("/api/v1/bench")];

/// An account must be at least this old to share sessions: one vote per account only means
/// something when accounts are not free to mint on the spot.
pub const MIN_ACCOUNT_DAYS: i64 = 7;
/// The channels everyone sees; Dev is in the aggregate only for developer accounts.
const PUBLIC: [&str; 3] = ["release", "beta", "alpha"];
const ALL: [&str; 4] = ["release", "beta", "alpha", "dev"];

/// `/bench`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", post(routes::submit))
        .route("/aggregate", get(routes::published))
        .route("/schema", get(routes::schema))
        .route("/mine", get(routes::mine).delete(routes::delete_mine))
        .route(
            "/exclusions/{user_id}",
            put(routes::exclude).delete(routes::include),
        )
}
