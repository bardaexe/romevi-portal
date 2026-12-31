// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The server panel: a server's owner, and the people they add, control the server from its page
//! here.
//!
//! **The link.** The server opens no port. It, and the small process that keeps it beside it, each
//! hold a request open here with the license key (`POST /game/panel/link`, answered with orders or
//! after [`HELD`]), as for punches, and send what came of each order (`POST /game/panel/answers`).
//! A browser's order (`POST /servers/{id}/panel/orders`) waits for that answer.
//!
//! **What stays where.** Orders and answers are in this process's memory only, for the seconds they
//! travel ([`Relay`]): never in the database, never in a log. That is also why the panel needs
//! the browser and the server on the same instance of the API (docs/deploy.md). The database has
//! who may do what, one line for each action (`kinds::target`) and the servers' hourly sums.
//!
//! **Rights.** The owner has every right and alone names people. The portal checks a person's right
//! for each order; the server checks it again, with what its owner allows in server.toml.
//!
//! A server's whitelist is a feature of its own (`whitelist`), which uses the panel's rights, its log
//! and its orders.

mod game;
mod kinds;
mod model;
mod people;
mod relay;
mod routes;
mod store;

use std::time::Duration;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post, put};
use uuid::Uuid;

use crate::platform::recent::Recent;
use crate::state::AppState;

pub use model::Give;
pub use relay::Relay;
pub use routes::{Access, access, carry, log_done};
pub use store::CLEANUP;

/// How long a server's request for orders is held open.
pub const HELD: Duration = Duration::from_secs(25);
/// How long an order waits for its answer: longer than the server lets a reader of its log wait.
pub const ANSWERED_WITHIN: Duration = Duration::from_secs(30);
/// The largest order: a piece of a template's zip.
const ORDER_MAX: usize = 1024 * 1024;
/// The largest answer: a piece of a backup, or a large file's text.
const ANSWER_MAX: usize = 2 * 1024 * 1024;

/// A piece of a file within this long of the last one is the same download.
const SAME_DOWNLOAD: Duration = Duration::from_secs(10 * 60);
/// The most downloads remembered.
const DOWNLOADS_MAX: usize = 10_000;

/// The files downloaded lately, by server, person and file, for `AppState`: one line in the log
/// for each.
pub type Downloads = Recent<(Uuid, Uuid, String)>;

pub fn downloads() -> Downloads {
    Recent::new(SAME_DOWNLOAD, DOWNLOADS_MAX)
}

/// `/game/panel`, with the server's license.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/link", post(game::link))
        .route(
            "/answers",
            post(game::answer).layer(DefaultBodyLimit::max(ANSWER_MAX)),
        )
        .route("/figures", post(game::figures))
}

/// Below `/servers`: the servers shared with someone, and each server's panel.
pub fn server_routes() -> Router<AppState> {
    Router::new()
        .route("/shared", get(people::shared))
        .route("/{id}/panel", get(routes::overview))
        .route(
            "/{id}/panel/orders",
            post(routes::order).layer(DefaultBodyLimit::max(ORDER_MAX)),
        )
        .route("/{id}/panel/people", get(people::list).post(people::add))
        .route(
            "/{id}/panel/people/{user}",
            put(people::change).delete(people::remove),
        )
        .route("/{id}/panel/log", get(routes::log))
        .route(
            "/{id}/panel/figures",
            get(routes::figures).delete(routes::forget_figures),
        )
}
