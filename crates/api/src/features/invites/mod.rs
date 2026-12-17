// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reaching a server behind a router that forwards no port: invite codes, and the portal as the
//! introducer of hole punching.
//!
//! **Reach.** A server tells the portal who it lets in (`reach` with its session and heartbeats,
//! from its `sv_reach`): `home` (its own network only), `friends` (invite codes) or `everyone`
//! (the public list and invite codes). Only `everyone` is listed (`reachability::LISTED`).
//!
//! **Codes** (`POST /game/invites`, the server's license, from the owner's `invite` command): 12
//! characters of Crockford base32 (60 random bits), shown once; only their SHA-256 is kept. A
//! code lasts 1 to 168 hours (24 by default), a server has at most [`MAX_LIVE_INVITES`] live, and
//! `POST /game/invites/revoke` ends them all. A `home` server gets none.
//!
//! **Using one** (`POST /launcher/invites/resolve`, the launcher's token): rate-limited by
//! address and by player. A code that is unknown, expired, revoked, or whose server is not
//! running (or is `home`) is the same 404, so nothing tells a guess near a real code. A good code
//! gives the server's address, port and key, and lets the player ask that server for punches for
//! [`GRANT_SECONDS`].
//!
//! **Punching** (`POST /launcher/punches`): the player's game learns where its router puts its
//! socket outside (STUN, on the very socket it will connect from) and tells the portal; the
//! address must be public and, when it is the same family, the one the request came from, so
//! a player cannot have a server send to someone else. The server waits for these
//! (`GET /game/punches?wait=15`, answered at once when one arrives on this instance, else within
//! [`RECHECK`] from the database) and sends each address a few datagrams from its game port, so
//! its router lets the player's connection in. A server learns a player's address only when that
//! player joins it; punches live a minute and are served once.

mod code;
mod model;
mod routes;
mod store;
mod waiters;

use std::time::Duration;

use axum::Router;
use axum::routing::{get, post};

use crate::state::AppState;

pub use store::CLEANUP;
pub use waiters::Waiters;

/// A code's life when the server names none, in hours.
pub const DEFAULT_HOURS: i64 = 24;
/// The longest a code lives, in hours: a week.
pub const MAX_HOURS: i64 = 7 * 24;
/// The most codes a server has live at once.
pub const MAX_LIVE_INVITES: i64 = 20;
/// How long a player who used a code may ask its server for punches: a long evening.
pub const GRANT_SECONDS: i64 = 12 * 60 * 60;
/// How long a punch waits for the server.
pub const PUNCH_SECONDS: i64 = 60;
/// The most punches waiting for one server: more are refused until it takes them.
pub const MAX_WAITING_PUNCHES: i64 = 64;
/// The most punches one answer gives a server.
pub const PUNCHES_PER_ANSWER: i64 = 32;
/// The longest a server's request for punches is held open.
pub const MAX_WAIT: Duration = Duration::from_secs(25);
/// While a request for punches is held open, the database is read again this often: a punch
/// made on another instance of the portal arrives within this.
pub const RECHECK: Duration = Duration::from_secs(2);
/// The STUN servers players' games ask where their router puts them: public, and the same ones
/// servers use by default.
pub const STUN: [&str; 2] = ["stun.cloudflare.com:3478", "stun.l.google.com:19302"];

/// `/game/invites`, `/game/invites/revoke` and `/game/punches`, with the server's license.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/invites", post(routes::create))
        .route("/invites/revoke", post(routes::revoke))
        .route("/punches", get(routes::punches))
}

/// `/launcher/invites/resolve` and `/launcher/punches`, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route("/invites/resolve", post(routes::resolve))
        .route("/punches", post(routes::punch))
}
