// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's own endpoints. The launcher signs in through the portal's OAuth 2.0 server
//! (`features::oauth`, client `romevi-launcher`, scope `launcher`) and calls these with its
//! access token as `Authorization: Bearer …` (`identity::launcher_token`). They accept nothing
//! else, and the browser API accepts no access token, so a stolen one cannot change a password or
//! delete an account.
//!
//! `GET /me`: who the launcher is signed in as.
//!
//! `POST /join` gives the launcher a join ticket for one game server (`platform::signing`): the
//! server checks the portal's signature and signs the player in, and never sees a token that
//! works on the portal.
//!
//! With the server's portal id (`server`), it also starts the player's play session there: a
//! server may ask for the profile of a player whose session is on it (`profile_sharing`). The
//! answer then also carries that server's key (protocol 17), read from its live lease at that
//! moment, and so does the ticket (claim `key`): the launcher connects with it pinned, and the
//! server refuses a ticket made for another key.
//!
//! `POST /reports` sends a problem report the player read in the launcher (its log, with names
//! and folders removed there) to support, as a bug ticket they follow on the portal.
//!
//! The rest of `/launcher` belongs to other features and is mounted beside these by the router:
//! friends, conversations (`chat`), the player's support tickets (`support`), people's profiles
//! (`profiles`) and reports of them (`reports`), telemetry tokens, profile requests, and the account page's list of launcher sign-ins (`accounts`).

mod model;
mod routes;
mod store;

use axum::Router;
use axum::routing::{get, post};

use crate::platform::http::csrf::Exempt;
use crate::state::AppState;

/// The launcher's own paths, with its token.
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Launcher("/api/v1/launcher/")];

/// The launcher's own part of `/launcher`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(routes::me))
        .route("/join", post(routes::join))
        .route("/reports", post(routes::report))
}
