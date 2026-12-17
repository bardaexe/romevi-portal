// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Conversations: direct messages between two friends, and groups whose owner adds their
//! friends. Stream Chat (getstream.io) keeps the messages and carries them to open pages; the
//! portal runs where no connection stays open, so Stream holds the browsers' sockets. The portal
//! stays in charge:
//!
//! - Conversations, their members and every message are made here, server-side, after the
//!   portal's own checks (friends, blocks, privacy). Server-side calls skip Stream's permission
//!   checks.
//! - A browser gets a token for its own user only ([`Chat::user_token`], one hour) and can only
//!   read: the channel type's grants let a member read a channel and see its members, and nobody
//!   create a channel, change members, or write from a browser ([`Chat::setup`]).
//! - Writing to someone directly needs you to be friends, neither to have blocked the other, and
//!   them to take messages (their privacy setting). Checked on every message, so unfriending or a
//!   block stops a conversation at once; what was said stays readable.
//! - Only friends who take messages can be added to a group, by its owner. Anyone may leave; an
//!   owner who leaves hands the group to whoever joined first.
//! - Support tickets stay in the portal's database. When one changes, its owner and the support
//!   staff get a `ticket_updated` event naming it, with no content, and their pages fetch it again
//!   through the API ([`ticket_changed`]).
//! - The launcher has no Stream connection: under `/launcher/chat` ([`launcher_routes`], its
//!   access token) it reads its conversations through the portal, which asks Stream
//!   server-side as the player, and writes and marks read through the same checks.

mod events;
mod groups;
mod inbox;
mod launcher;
mod model;
mod routes;
mod store;
mod stream;

use axum::Router;
use axum::routing::{delete, get, patch, post};

use crate::state::AppState;

pub use events::{account_deleted, conversations_of, profile_changed, ticket_changed};
pub use stream::Chat;

/// `/chat`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/token", get(routes::token))
        .route("/direct", post(routes::direct))
        .route("/groups", post(routes::new_group))
        .route(
            "/groups/{id}",
            patch(groups::rename).delete(groups::delete_group),
        )
        .route("/groups/{id}/members", post(groups::add_members))
        .route("/groups/{id}/members/{user}", delete(groups::remove_member))
        .route("/conversations/{id}", get(routes::one))
        .route("/conversations/{id}/messages", post(routes::send))
        .route("/conversations/{id}/read", post(routes::read))
}

/// `/launcher/chat`: the launcher's conversations, with its token.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route("/conversations", get(launcher::conversations))
        .route("/conversations/{id}", get(launcher::thread))
        .route("/conversations/{id}/messages", post(launcher::send))
        .route("/conversations/{id}/read", post(launcher::read))
}
