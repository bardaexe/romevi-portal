// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Assets: a user's scripts, that only the servers they pick can run. For ROME VI developers
//! for now ([`developer`]): everyone else gets 404 here.
//!
//! Each upload becomes a version: the zip is checked (sizes, paths, a manifest) and repacked
//! with the resource's own files, unchanged ([`package`]). Servers download it with their license
//! (`features::hosted_assets`) and check it against its SHA-256.

mod developer;
mod manifest;
mod model;
pub mod package;
mod routes;
mod store;
mod upload;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, patch, post, put};

use crate::features::quotas::UPLOAD_CAP;
use crate::state::AppState;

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
