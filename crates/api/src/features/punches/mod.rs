// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reaching a server behind a router that forwards no port: the portal as the introducer of
//! hole punching, for servers in the public list.
//!
//! **Which servers.** Most home routers let a datagram in only from an address the PC inside sent
//! to first, and keep one port outside for every address it talks to. A server asks two STUN
//! servers where its router puts it; when both see the same port, its heartbeat names that port
//! (`outside_port`), and the server is listed even when the portal's probe cannot get in
//! (`reachability::LISTED`). The list then gives that port and `punch: true` for it.
//!
//! **Punching** (`POST /launcher/punches`): the player's game learns where its router puts its
//! socket outside (STUN, on the very socket it will connect from) and tells the portal; the
//! server must be in the public list, and the address must be public and, when it is the same
//! family, the one the request came from, so a player cannot have a server send to someone else.
//! The server waits for these (`GET /game/punches?wait=15`, answered at once when one arrives:
//! a punch made on this instance rings the server's bell, one made on another reaches every
//! instance through PostgreSQL's notifications (`romevi_punches`, a trigger on `server_punches`,
//! [`subscription`]); only while this instance's notification connection is down is the database
//! read every [`RECHECK`] instead) and sends each address a few
//! datagrams from its game port, so its router lets the player's connection in. A server learns a
//! player's address only when that player joins it; punches live a minute and are served once,
//! and a player may ask for a few a minute.

mod model;
mod routes;
mod store;
mod waiters;

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::routing::{get, post};
use futures::FutureExt;

use crate::platform::notices::{Notice, Subscription};
use crate::state::AppState;

pub use store::CLEANUP;
pub use waiters::Waiters;

/// How long a punch waits for the server.
pub const PUNCH_SECONDS: i64 = 60;
/// The most punches waiting for one server: more are refused until it takes them.
pub const MAX_WAITING_PUNCHES: i64 = 64;
/// The most punches one answer gives a server.
pub const PUNCHES_PER_ANSWER: i64 = 32;
/// The longest a server's request for punches is held open.
pub const MAX_WAIT: Duration = Duration::from_secs(25);
/// While a request for punches is held open, only while notifications do not arrive, the
/// database is read again this often: a punch made on another instance of the portal then
/// arrives within this.
pub const RECHECK: Duration = Duration::from_secs(2);
/// The channel a new punch is announced on (migration 0023): its server's id.
const CHANNEL: &str = "romevi_punches";

/// Punches announced by any instance wake this instance's waiting requests; when the
/// connection is made again, every waiting request reads (announcements may have been missed).
pub fn subscription(state: AppState) -> Subscription {
    Subscription {
        channel: CHANNEL,
        handler: Arc::new(move |notice| {
            match notice {
                Notice::Received(payload) => match payload.parse() {
                    Ok(server) => state.punch_waiters.ring(server),
                    Err(_) => tracing::warn!(%payload, "a punch announcement without a server id"),
                },
                Notice::Connected => state.punch_waiters.ring_all(),
            }
            futures::future::ready(Ok(())).boxed()
        }),
    }
}

/// `/game/punches`, with the server's license.
pub fn game_routes() -> Router<AppState> {
    Router::new().route("/punches", get(routes::punches))
}

/// `/launcher/punches`, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/punches", post(routes::punch))
}
