// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Accounts: signing up, in and out, email confirmation, password reset (`/auth`), and the
//! signed-in person's own account (`/account`): profile, privacy, picture, email, password,
//! sessions, launcher sign-ins, deletion.

pub mod avatar;
mod model;
pub mod names;
mod profile;
mod public;
mod security;
mod signin;
mod signup;
mod store;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{delete, get, patch, post, put};

use crate::state::AppState;

pub use names::{NameFilter, rebuild_regularly, subscription};
pub use profile::forget_avatar;

pub use store::CLEANUP;

/// `/auth`.
pub fn auth_routes() -> Router<AppState> {
    Router::new()
        .route("/register", post(signup::register))
        .route("/login", post(signin::login))
        .route("/logout", post(signin::logout))
        .route("/me", get(signin::me))
        .route("/availability", get(signup::availability))
        .route("/email/verify", post(signup::verify_email))
        .route("/email/resend", post(signup::resend_verification))
        .route("/password/forgot", post(signin::forgot_password))
        .route("/password/reset", post(signin::reset_password))
}

/// `/account`.
pub fn account_routes() -> Router<AppState> {
    Router::new()
        .route("/profile", patch(profile::update_profile))
        .route("/privacy", put(profile::update_privacy))
        .route(
            "/avatar",
            post(profile::set_avatar)
                .delete(profile::remove_avatar)
                .layer(DefaultBodyLimit::max(
                    avatar::MAX_BYTES + crate::platform::picture::FORM_ROOM,
                )),
        )
        .route("/terms", post(security::accept_terms))
        .route("/email", post(security::change_email))
        .route("/password", post(security::change_password))
        .route("/sessions", get(security::sessions))
        .route("/sessions/{id}", delete(security::end_session))
        .route("/sessions/others", delete(security::end_other_sessions))
        .route("/launchers", get(security::launcher_signins))
        .route("/launchers/{id}", delete(security::end_launcher_signin))
        .route("/", delete(security::delete_account))
}

/// The part of `/public` that is accounts': profile pictures.
pub fn public_routes() -> Router<AppState> {
    Router::new().route("/avatars/{user}/{tag}", get(public::avatar))
}

/// The launcher sign-ins' first paths, `/launcher/signins` (`GET`, `DELETE /{id}`), kept as
/// aliases of `/account/launchers`: the same handlers, with the browser session.
pub fn launcher_signin_routes() -> Router<AppState> {
    Router::new()
        .route("/", get(security::launcher_signins))
        .route("/{id}", delete(security::end_launcher_signin))
}
