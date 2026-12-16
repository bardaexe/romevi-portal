// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The public server list: what the launcher and the portal show players. No sign-in.
//!
//! A server is online for players only while its lease is live and the portal reached it from
//! the internet in the last three minutes (`reachability::LISTED`); one nobody can join is left
//! out of the list, and its page shows it offline.
//!
//! Every instance rebuilds the list from the database at most every few seconds and answers
//! everyone from that copy ([`ListCache`]); [`changed`] drops this instance's copy at once.

mod cache;
mod model;
mod pictures;
mod routes;
mod store;

use axum::Router;
use axum::routing::get;

use crate::state::AppState;

pub use cache::ListCache;
pub use model::Listing;
pub use pictures::Kind;

/// The server part of `/public`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/servers", get(routes::list))
        .route("/servers/{id}", get(routes::one))
        .route("/servers/{id}/page", get(routes::page))
        .route("/servers/{id}/pictures/{kind}/{tag}", get(routes::picture))
        .route("/stats", get(routes::stats))
}

/// Something players see changed: the next request on this instance rebuilds the list (the
/// others' copies are 5 s old at most).
pub async fn changed(state: &AppState) {
    state.server_list.invalidate().await;
}
