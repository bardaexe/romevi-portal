// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Friends: requests, the list with the server each friend plays on, and blocks.
//!
//! A request is a `friendships` row without `accepted_at`; accepting sets it. One row per pair,
//! whoever asked, so two people asking each other at once simply become friends. A block removes
//! the friendship and stops requests both ways; the blocked person is not told.
//!
//! The browser reaches these routes under `/friends` with its session, the launcher under
//! `/launcher/friends` with its token (`identity::Viewer`).

mod model;
mod routes;
mod store;

use std::time::Duration;

use axum::Router;
use axum::routing::{delete, get, post, put};

use crate::platform::recent::Recent;
use crate::state::AppState;

pub use model::Person;

/// The accounts whose sign of life was recorded lately, for `AppState`: at most one write a
/// minute each.
pub fn seen() -> Recent<uuid::Uuid> {
    Recent::new(Duration::from_secs(60), 100_000)
}

/// `/friends` (and `/launcher/friends`).
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(routes::list))
        .route("/requests", post(routes::request))
        .route("/{user}", delete(routes::remove))
        .route("/{user}/accept", post(routes::accept))
        .route("/{user}/block", put(routes::block).delete(routes::unblock))
}
