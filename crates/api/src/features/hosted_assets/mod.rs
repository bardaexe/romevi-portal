// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a running game server downloads: a server with a live lease gets the newest version of
//! each asset assigned to it, a zip it checks against the SHA-256 listed here.

mod routes;
mod store;

use axum::Router;
use axum::routing::get;

use crate::state::AppState;

/// The assets part of `/game`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/assets", get(routes::assets))
        .route("/assets/{version}/package", get(routes::asset_package))
}
