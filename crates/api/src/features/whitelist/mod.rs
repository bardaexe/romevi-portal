// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's whitelist: while it is on, only the accounts on it may join.
//!
//! **Who decides.** The game server, at its door, by the account the join ticket vouches for. The
//! list is changed here, by the server's owner and the people with the right `whitelist` in its
//! panel, or from the server's own console (`POST /game/whitelist/change`).
//!
//! **How the server gets it.** Its lease (`hosting`) answers with [`Told`]: whether the whitelist is on,
//! and the list's revision. Another revision than the one it has means it takes the list anew
//! (`POST /game/whitelist`) and keeps it on its disk. A change made here also rings it through the
//! panel (`whitelist.look`), so it counts at once.
//!
//! **What the server gets.** Accounts, names and end dates. Notes stay here, for the staff.
//!
//! **The server's own word.** A server whose server.toml does not let the portal change its whitelist
//! says so with its session ([`set_locked`]): then only its console changes it.

mod game;
mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post, put};
use uuid::Uuid;

use crate::platform::error::ApiResult;
use crate::state::AppState;

pub use model::Told;
pub use store::CLEANUP;

/// The most players on one server's list: what the server takes in one answer (1 MiB) with room.
const PLAYERS_MAX: i64 = 5000;

/// Below `/servers`.
pub fn server_routes() -> Router<AppState> {
    Router::new()
        .route("/{id}/whitelist", get(routes::show).put(routes::set))
        .route("/{id}/whitelist/players", post(routes::add))
        .route(
            "/{id}/whitelist/players/{user}",
            put(routes::change).delete(routes::remove),
        )
}

/// `/game/whitelist`, with the server's license.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/", post(game::take))
        .route("/change", post(game::change))
}

/// What a server's lease answers of its whitelist; none when it never had one.
pub async fn told(state: &AppState, server: Uuid) -> ApiResult<Option<Told>> {
    let state = store::state(&state.db, server).await?;
    Ok(state.map(|state| Told {
        enabled: state.enabled,
        revision: state.revision,
    }))
}

/// Whether the server's own settings keep its whitelist from being changed here.
pub async fn set_locked(state: &AppState, server: Uuid, locked: bool) -> ApiResult<()> {
    Ok(store::set_locked(&state.db, server, locked).await?)
}
