// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The public server list: what the launcher and the portal show players. No sign-in.
//!
//! A server is online for players only while its lease is live and the portal reached it from
//! the internet in the last three minutes (`reachability::LISTED`); one nobody can join is left
//! out of the list, and its page shows it offline.
//!
//! Every instance answers everyone from its copy of the list ([`ListCache`]). It is rebuilt
//! when something the list shows changed, which every instance hears from PostgreSQL
//! (`romevi_listing`, triggers on leases, servers and users: [`subscription`]), or when a row
//! could change with time alone (a lease or a probe running out), and at least every minute.
//! While this instance's notification connection is down, every few seconds as before.
//! [`changed`] drops this instance's copy at once.

mod cache;
mod model;
mod pictures;
mod routes;
mod store;

use std::sync::Arc;

use axum::Router;
use axum::routing::get;
use futures::FutureExt;

use crate::platform::notices::Subscription;
use crate::state::AppState;

pub use cache::ListCache;
pub use model::Listing;
pub use pictures::Kind;

/// The channel changes to the list are announced on (migration 0023).
const CHANNEL: &str = "romevi_listing";

/// The server part of `/public`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/servers", get(routes::list))
        .route("/servers/{id}", get(routes::one))
        .route("/servers/{id}/page", get(routes::page))
        .route("/servers/{id}/pictures/{kind}/{tag}", get(routes::picture))
        .route("/stats", get(routes::stats))
}

/// Something the list shows changed on some instance, or the connection was made again (changes
/// may have been missed): this instance's copy is outdated.
pub fn subscription(state: AppState) -> Subscription {
    Subscription {
        channel: CHANNEL,
        handler: Arc::new(move |_notice| {
            state.server_list.outdated();
            futures::future::ready(Ok(())).boxed()
        }),
    }
}

/// Something players see changed: the next request on this instance rebuilds the list (the
/// others hear of it from the database, and their copies are 5 s old at most).
pub async fn changed(state: &AppState) {
    state.server_list.invalidate().await;
}
