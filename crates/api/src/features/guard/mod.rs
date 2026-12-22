// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The anti-cheat's public part: a thin proxy to the guard service, which is a program of its own
//! with its own database (`PORTAL_GUARD_URL`). The portal says who is asking (accounts, licenses,
//! staff roles), limits and records it, and passes the rest on unread. What the service looks for
//! and how it decides is not here.
//!
//! Without the service (`PORTAL_GUARD_URL` not set) the portal has no anti-cheat: joins ask
//! nobody, and these routes answer `503 guard_unavailable`.
//!
//! - `join`: may this player join, and what the ticket says about it. Project test servers too:
//!   those are the portal's own rule and work without the service.
//! - `player`: the launcher's guard session, and a player's own standing and appeals.
//! - `release`: a release run's signed note, which only the service can read.
//! - `game`: a server's flags, bans and guard sessions.
//! - `staff`: what reviewers and admins see and decide.
//! - `collecting`: the switches for what may be read about a PC, which need the privacy page.
//! - `follow`: keeps `account_standing` in step, so a ban holds while the service is down, and
//!   passes account deletions on.

mod client;
mod collecting;
mod follow;
mod game;
mod join;
mod player;
mod release;
mod staff;
mod store;

use axum::Router;
use axum::routing::{delete, get, post, put};

use crate::state::AppState;

pub use client::Guard;
pub use follow::{account_deleted, follow, step};
pub use join::{Admission, JoinRequest, admit};

/// `/launcher/guard`, with the launcher's token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route("/session", post(player::open_session))
        .route("/reports", post(player::report))
}

/// The part of `/account` that is about bans.
pub fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/standing", get(player::standing))
        .route("/appeals", post(player::file_appeal))
        .route("/appeals/{id}", get(player::appeal))
}

/// `/game/guard`, with a license key.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/sessions", get(game::sessions))
        .route("/flags", post(game::flags))
        .route("/bans", get(game::bans).post(game::ban))
        .route("/bans/{id}", delete(game::unban))
}

/// A release run's note for the service, with the release token.
pub fn release_routes() -> Router<AppState> {
    Router::new().route("/releases/notes", post(release::note))
}

/// `/admin/guard`: the portal's own part, and everything `staff::PASSED_ON` names.
pub fn admin_routes() -> Router<AppState> {
    let own = Router::new()
        .route("/status", get(staff::status))
        .route("/collecting", staff::collecting().post(collecting::set))
        .route("/test-joins", get(staff::test_joins))
        .route("/names", post(staff::names))
        .route("/reviewers", get(staff::reviewers))
        .route("/reviewers/{id}", put(staff::set_reviewer))
        .route("/accounts/{id}/standing", get(staff::standing))
        .route("/accounts/{id}/stored", get(staff::stored));
    staff::PASSED_ON.iter().fold(own, |router, route| {
        router.route(route.path, route.handler())
    })
}
