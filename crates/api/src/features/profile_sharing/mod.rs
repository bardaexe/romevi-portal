// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game server gets to know of a player. The values always come from here, never from the
//! player's PC, and only for a player who is on that server now.
//!
//! **Who they are** (`POST /game/players`, the server's license): username, nickname and picture
//! of the accounts that joined, for every server, without a decision.
//!
//! **The rest is shared or not** (`email`, `about`): a server's script asks for it, and the player
//! decides what it gets, per server and per field.
//!
//! **Decisions** (`profile_shares`): per (player, server, field), `shared`, `refused` or
//! `never`; no row is undecided. Only `shared` fields are ever answered, and `email` only while
//! it is verified.
//!
//! **Asking** (`POST /game/profiles`, the server's license): the server names the player by
//! their portal account. It may ask only about a player on it now: the player's newest play
//! session (`play_sessions`, made when their launcher got a join ticket naming this server) is
//! on this server, and it started moments ago or the server's heartbeats list the player. A
//! field that is undecided, or refused and not yet asked in this session, is put to the player
//! (`profile_requests`): at most once per field per session, never after `never`. The answer
//! is then read with `POST /game/profiles/poll` once the player answered or the request
//! expired (two minutes); what is still undecided is refused, and stays askable.
//!
//! **Prompting** (`/launcher/profile-requests/{id}`, the launcher's token): the server tells
//! the player's launcher the request's id over its lease; the launcher reads the request here
//! (the server's name as the portal lists it, never anything the server sent), shows it, and
//! sends the player's answer here.
//!
//! **Before a join** (`/launcher/profile-shares`, the launcher's token): the launcher reads which
//! servers get the player's email address and about text, asks them before they join a server that
//! wants one without an answer, and sends the answer here.
//!
//! **Afterwards** (`/account/profile-shares`, the browser session): the player sees each server
//! with a switch per field, turns fields on or off (off stops future answers; what a server
//! already got cannot be taken back), and lets a server ask again after "Don't ask again".
//!
//! Profile values are never logged.

mod account;
mod game;
mod launcher;
mod model;
mod store;

use axum::Router;
use axum::routing::{get, post, put};
use uuid::Uuid;

use crate::platform::error::ApiResult;
use crate::state::AppState;

pub use store::CLEANUP;

/// The fields the player decides about, in the order they are shown. Username, nickname and
/// picture are not among them: every server a player joins gets those (`game::players`).
pub const FIELDS: [&str; 2] = ["email", "about"];
/// How long the player has to answer a prompt.
pub const ASK_SECONDS: i64 = 120;
/// The most fields one prompt may ask for (repeats included).
pub const MAX_ASKED: usize = 16;

/// `POST /game/players`, `/game/profiles` and `/game/profiles/poll`.
pub fn game_routes() -> Router<AppState> {
    Router::new()
        .route("/players", post(game::players))
        .route("/profiles", post(game::ask))
        .route("/profiles/poll", post(game::poll))
}

/// `GET` and `POST /launcher/profile-requests/{id}`, `GET /launcher/profile-shares` and
/// `PUT /launcher/profile-shares/{server}`.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/profile-requests/{id}",
            get(launcher::prompt).post(launcher::answer),
        )
        .route("/profile-shares", get(launcher::shares))
        .route("/profile-shares/{server}", put(launcher::share))
}

/// `/account/profile-shares`.
pub fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/profile-shares", get(account::list))
        .route("/profile-shares/{server}", put(account::set))
        .route(
            "/profile-shares/{server}/ask-again",
            post(account::ask_again),
        )
}

/// A launcher got a join ticket for `server` (a listed server's portal id): the player's new
/// play session there. An id no server has is ignored.
pub async fn joined(state: &AppState, user: Uuid, server: Uuid) -> ApiResult<()> {
    store::start_session(&state.db, user, server).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::game::fields;

    #[test]
    fn fields_are_checked_and_put_in_order() {
        let asked = |list: &[&str]| {
            fields(
                &list
                    .iter()
                    .map(|field| field.to_string())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            asked(&["about", "email", "about"]).unwrap(),
            vec!["email", "about"]
        );
        assert!(asked(&[]).is_err());
        assert!(asked(&["password"]).is_err());
        assert!(asked(&["nickname"]).is_err(), "not a decision");
        assert!(asked(&["Email"]).is_err());
    }
}
