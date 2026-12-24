// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The API a ROME VI game server calls, authenticated by its license key:
//! `Authorization: License romevi_sk_…` (`identity::license`).
//!
//! **One server per license, enforced.** A server process starts a lease (`POST /session`) with
//! a random instance id it made at startup, then renews it (`POST /heartbeat`) every
//! `heartbeat_seconds`. While a lease is live, no other instance can take it: a second copy
//! started with the same key gets `409 license_in_use`. A lease that is not renewed expires after
//! `lease_seconds`, so a crashed server frees its key within a minute and a half. The check is one
//! conditional upsert on the lease row, so it holds with any number of API instances.
//!
//! **Listing.** The server list shows a live lease that players can reach. The address is where
//! the request came from, never one the server names, so the list cannot be pointed at someone
//! else's machine. The portal probes that address and port right after a session starts and
//! about once a minute after (`reachability`); a server it cannot reach is not listed, and its
//! owner sees why.
//!
//! **Behind a relay.** A server its owner hosts behind a relay (a program the owner runs on a
//! machine with a public address, forwarding players' packets to the server) starts its session
//! with `relayed: true`. The request's address is then not stored at all: the lease is unplaced
//! (not listed, not probed) until a heartbeat names the relay (`relay: "ip:port"`), and then
//! listed at the relay once the probe reached the server's key there. A new or changed relay
//! unlists the server until it is probed (at once, at most once per probe interval). The reply
//! says `relayed: true`, so a server knows the portal kept its address out.
//!
//! **Server key.** A protocol 17 server sends its key with the session (`key`, 64 hex: SHA-256
//! of its certificate's SubjectPublicKeyInfo). The portal keeps it on the lease, replaced by each
//! new session, and vouches for it: "the holder of this license, at this address, uses this key".
//! The probe connects with it pinned, and players' launchers get it with the list and their join
//! ticket (`listing`, `launcher`). Older servers send none.
//!
//! **Page.** What players see of the server (name, description, tags, country, details, logo
//! and banner) is set by its owner in the portal (`servers`). A page an older server still sends
//! with its heartbeat is ignored.
//!
//! **Behind a router.** Each heartbeat names the port the server's router gives it outside
//! (`outside_port`) when players can punch through that router, or none; a new session starts
//! without. Such a server is listed even when the probe cannot get in (`punches`).
//!
//! **Presence.** Each heartbeat names the portal accounts playing, so their friends see which
//! server they are on, and records the hour's most players for the 24-hour peak. The list is
//! written only when it differs from what the lease last wrote (its hash is kept on the lease),
//! or every ten minutes anyway; in between the heartbeat renews the rows' `seen_at` itself.
//!
//! The rest of `/game` is mounted beside this by the router: the assets a server downloads
//! (`hosted_assets`) and players' profiles (`profile_sharing`).

mod model;
mod routes;
mod store;

use std::time::Duration;

use axum::Router;
use axum::http::HeaderMap;
use axum::routing::post;
use uuid::Uuid;

use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::csrf::Exempt;
use crate::platform::recent::Recent;
use crate::state::AppState;

pub use store::CLEANUP;

/// A playing account's `seen_at` is renewed by a heartbeat once it is this old (friends'
/// "playing" allows 90 s, profile sharing 120 s).
pub const PRESENCE_SEEN_SECONDS: i64 = 45;
/// An unchanged player list is written again after this long, whatever happened to its rows.
pub const PRESENCE_REWRITE_SECONDS: i64 = 600;
/// How long after a heartbeat here the lease is known to be held without asking the database:
/// under `LEASE_SECONDS`, which the heartbeat just gave it.
const LEASE_KNOWN_FOR: Duration = Duration::from_secs(60);
/// The most leases remembered.
const LEASES_KNOWN_MAX: usize = 10_000;

/// Game servers authenticate with their license key, never a cookie: everything under `/game`
/// (this feature's, `hosted_assets`' and `profile_sharing`'s game side).
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Prefix("/api/v1/game/")];

pub const LEASE_SECONDS: i64 = 90;
pub const HEARTBEAT_SECONDS: i64 = 30;

/// The leases, by (server, instance), whose heartbeat or session reached this instance lately,
/// for `AppState`: [`require_lease`] answers for them without a query.
pub fn leases_known() -> Recent<(Uuid, Uuid)> {
    Recent::new(LEASE_KNOWN_FOR, LEASES_KNOWN_MAX)
}

/// The session part of `/game`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/session", post(routes::start_session))
        .route("/heartbeat", post(routes::heartbeat))
        .route("/release", post(routes::release))
}

/// The instance must hold the live lease: `X-ROMEVI-Instance` on GETs, `instance_id` in bodies.
/// A lease renewed here in the last minute is known to be held; otherwise the database is asked
/// (and its answer not remembered: the lease may end in a second).
pub async fn require_lease(state: &AppState, server_id: Uuid, instance: Uuid) -> ApiResult<()> {
    if state.leases_known.fresh(&(server_id, instance)) {
        return Ok(());
    }
    if store::holds_lease(&state.db, server_id, instance).await? {
        Ok(())
    } else {
        Err(ApiError::conflict(
            "lease_lost",
            "start a session with this license first",
        ))
    }
}

/// The instance id a GET names in `X-ROMEVI-Instance`.
pub fn instance_header(headers: &HeaderMap) -> ApiResult<Uuid> {
    headers
        .get("x-romevi-instance")
        .and_then(|header| header.to_str().ok())
        .and_then(|header| header.parse().ok())
        .ok_or_else(|| ApiError::bad("instance_missing", "send X-ROMEVI-Instance: <instance id>"))
}
