// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Assets: a user's scripts, that only the servers they pick can run.
//!
//! Each upload becomes a version: the zip is checked (sizes, paths, a manifest) and repacked
//! with the resource's own files, unchanged ([`package`]). Servers download it with their license
//! (`features::hosted_assets`) and check it against its SHA-256.

mod model;
pub mod package;
mod routes;
mod store;
mod upload;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, patch, post, put};

use crate::state::AppState;

/// Uploads above this never reach the handler, whatever the plan.
pub const UPLOAD_CAP: usize = 64 * 1024 * 1024;

/// `/assets`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(routes::list).post(routes::create))
        .route(
            "/{id}",
            get(routes::one)
                .patch(routes::update)
                .delete(routes::remove),
        )
        .route(
            "/{id}/versions",
            post(upload::upload).layer(DefaultBodyLimit::max(UPLOAD_CAP)),
        )
        .route("/{id}/versions/{version_id}", patch(routes::update_version))
        .route("/{id}/servers", put(routes::assign))
}
