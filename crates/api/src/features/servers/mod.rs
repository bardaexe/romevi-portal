// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The signed-in user's game servers and their license keys.
//!
//! Here the owner sets everything players see of a server: its name in the list, description,
//! tags, country, extra details, logo and banner ([`page`]), and whether it is listed.
//! Pictures are drawn again at fixed sizes; nothing else of the uploaded file is kept.
//!
//! A license key (`romevi_sk_…`, `identity::license`) is what a ROME VI server runs with. It is
//! shown once, when made or rotated; the portal keeps only its SHA-256 and the first characters to
//! recognise it by.

mod model;
pub mod page;
mod pictures;
mod routes;
mod store;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};

use crate::platform::picture;
use crate::state::AppState;

/// `/servers`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(routes::list).post(routes::create))
        .route(
            "/{id}",
            get(routes::one)
                .patch(routes::update)
                .delete(routes::remove),
        )
        .route("/{id}/license", post(routes::rotate))
        .route(
            "/{id}/pictures/{kind}",
            post(pictures::set_picture)
                .delete(pictures::remove_picture)
                .layer(DefaultBodyLimit::max(
                    picture::MAX_BYTES + picture::FORM_ROOM,
                )),
        )
}
