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
//! **Server key.** A protocol 17 server sends its key with the session (`key`, 64 hex: SHA-256
//! of its certificate's SubjectPublicKeyInfo). The portal keeps it on the lease, replaced by each
//! new session, and vouches for it: "the holder of this license, at this address, uses this key".
//! The probe connects with it pinned, and players' launchers get it with the list and their join
//! ticket (`listing`, `launcher`). Older servers send none.
//!
//! **Page.** What players see of the server (name, description, tags, country, details, logo
//! and banner) is set by its owner in the portal (`servers`). A page an older server still sends
//! from server.cfg is ignored.
//!
//! **Reach.** A server says who it lets in (`reach`: `home`, `friends` or `everyone`, from its
//! `sv_reach`) with its session and heartbeats, and the port its router gives it outside
//! (`outside_port`, heartbeats) once it knows it; only `everyone` servers are listed. Invite codes
//! and punches for the others are `invites`.
//!
//! **Presence.** Each heartbeat names the portal accounts playing, so their friends see which
//! server they are on, and records the hour's most players for the 24-hour peak.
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

/// How often a player's presence on a server is written.
const PRESENCE_EVERY: Duration = Duration::from_secs(45);
/// The most player-and-server pairs remembered.
const PRESENCE_MAX: usize = 10_000;

/// Game servers authenticate with their license key, never a cookie: everything under `/game`
/// (this feature's, `hosted_assets`' and `profile_sharing`'s game side).
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Prefix("/api/v1/game/")];

pub const LEASE_SECONDS: i64 = 90;
pub const HEARTBEAT_SECONDS: i64 = 30;

/// The players each lease reported lately, for `AppState`. An unchanged list is written again
/// after 45 s, so with a heartbeat every 30 s a playing account's row is never more than a
/// minute old (friends' "playing" allows 90 s).
pub fn presence_written() -> Recent<(Uuid, Uuid), u64> {
    Recent::new(PRESENCE_EVERY, PRESENCE_MAX)
}

/// The session part of `/game`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/session", post(routes::start_session))
        .route("/heartbeat", post(routes::heartbeat))
        .route("/release", post(routes::release))
}

/// The instance must hold the live lease: `X-ROMEVI-Instance` on GETs, `instance_id` in bodies.
pub async fn require_lease(state: &AppState, server_id: Uuid, instance: Uuid) -> ApiResult<()> {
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
