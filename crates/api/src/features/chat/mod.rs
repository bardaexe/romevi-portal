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
//! - The launcher shows the same conversations with the portal's own components: it has every
//!   route above under `/launcher/chat` with its access token ([`launcher_routes`]). It carries no
//!   Stream client: it reads its conversations through the portal (`launcher.rs`), which asks
//!   Stream server-side as the player, and hears what happens from the portal (`live.rs`, `listen.rs`).

mod events;
mod groups;
mod inbox;
mod launcher;
mod listen;
mod live;
mod model;
mod routes;
mod store;
mod stream;

use axum::Router;
use axum::routing::{delete, get, patch, post};

use crate::identity::{Auth, LauncherAuth};
use crate::state::AppState;

pub use events::{account_deleted, conversations_of, profile_changed, ticket_changed};
pub use live::{Live, subscription};
pub use stream::Chat;

/// `/chat`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/token", get(routes::token::<Auth>))
        .route("/direct", post(routes::direct::<Auth>))
        .route("/groups", post(routes::new_group::<Auth>))
        .route(
            "/groups/{id}",
            patch(groups::rename::<Auth>).delete(groups::delete_group::<Auth>),
        )
        .route("/groups/{id}/members", post(groups::add_members::<Auth>))
        .route(
            "/groups/{id}/members/{user}",
            delete(groups::remove_member::<Auth>),
        )
        .route("/conversations/{id}", get(routes::one::<Auth>))
        .route("/conversations/{id}/messages", post(routes::send::<Auth>))
        .route("/conversations/{id}/read", post(routes::read::<Auth>))
}

/// `/launcher/chat`: the same conversations with the launcher's token: `/chat`'s own handlers, the
/// reads a browser makes at Stream, and what happens as it happens.
pub fn launcher_routes() -> Router<AppState> {
    Router::new()
        .route("/token", get(routes::token::<LauncherAuth>))
        .route("/direct", post(routes::direct::<LauncherAuth>))
        .route("/groups", post(routes::new_group::<LauncherAuth>))
        .route(
            "/groups/{id}",
            patch(groups::rename::<LauncherAuth>).delete(groups::delete_group::<LauncherAuth>),
        )
        .route(
            "/groups/{id}/members",
            post(groups::add_members::<LauncherAuth>),
        )
        .route(
            "/groups/{id}/members/{user}",
            delete(groups::remove_member::<LauncherAuth>),
        )
        .route("/events", get(listen::events))
        .route("/conversations", get(launcher::conversations))
        .route("/conversations/{id}", get(launcher::thread))
        .route(
            "/conversations/{id}/messages",
            post(routes::send::<LauncherAuth>),
        )
        .route(
            "/conversations/{id}/read",
            post(routes::read::<LauncherAuth>),
        )
}
