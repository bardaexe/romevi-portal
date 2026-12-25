// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Downloads: the launcher, the client builds and the dedicated server, per channel and system.
//! The dev channel is for the developer role: it is not listed and its files are not served to
//! anyone else. Files live in storage (R2).
//!
//! Reading is open to the browser session and to the launcher's access token (`MaybeViewer`), so
//! the launcher installs each channel's newest client from here under the same rule. The token is
//! accepted by these reads only, as by `features::launcher`. A game server reads them with its
//! license key, as the account that owns it: a server follows Dev only when its owner is a
//! developer, and `?channel=dev` answers `403 developer_only` otherwise.
//!
//! Release tooling, with the release token (`Authorization: Bearer …`): asks for an upload link
//! (`POST /releases/uploads`), sends the file straight to storage with it, then registers the
//! release. Registration checks the file is there, and signs its manifest (`manifest`),
//! for which it reads what the package holds (`contents`).
//!
//! The anti-cheat's program is a release too, but no download for people: only the launcher gets it
//! (`guard_program`), and `/downloads` never names it.
//!
//! ROME VI as a mod ([`MOD`]) is published signed and with its files listed, or not at all: the
//! launcher and the mod take nothing else. `mod_feed` gives it to a game without a launcher, and
//! `romevi.dll` to players and mod sites.
//!
//! Each release has a manifest, signed with the release key (`manifest`): what the launcher checks
//! a build's files against.

mod contents;
mod downloads;
mod guard_program;
mod manifest;
mod mod_feed;
mod model;
mod publish;
mod store;

use axum::Router;
use axum::routing::{delete, get, post};

use crate::platform::http::csrf::Exempt;
use crate::state::AppState;

/// Release tooling authenticates with its release token.
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Prefix("/api/v1/releases")];

const CHANNELS: [&str; 2] = ["release", DEV_CHANNEL];
/// The channel only accounts with the developer role see.
const DEV_CHANNEL: &str = "dev";
const PRODUCTS: [&str; 6] = ["launcher", "build", "client", "server", GUARD, MOD];
/// The anti-cheat's program: published, and never listed.
const GUARD: &str = "guard";
/// ROME VI as a mod for other game runtimes: the framework with the launcher that runs beside such
/// a game. It is loaded into a game this launcher did not start, so nothing unsigned is published.
const MOD: &str = "mod";
/// The systems a release is published for: macOS is not one (dropped, migration 25).
const PLATFORMS: [&str; 3] = ["windows", "linux", "any"];

/// `/launcher/guard/program`: the anti-cheat's program, with the launcher's token.
pub fn launcher_guard_routes() -> Router<AppState> {
    Router::new()
        .route("/program", get(guard_program::latest))
        .route("/program/file", get(guard_program::file))
}

/// `/downloads` and `/releases`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/downloads", get(downloads::latest))
        .route("/downloads/history", get(downloads::history))
        .route("/downloads/keys", get(manifest::keys))
        .route("/downloads/mod", get(mod_feed::latest))
        .route("/downloads/romevi.dll", get(mod_feed::first_dll))
        .route("/downloads/{id}", get(downloads::link))
        .route("/downloads/{id}/manifest", get(manifest::of_release))
        .route("/downloads/{id}/file", get(downloads::file))
        .route("/releases", get(publish::builds).post(publish::register))
        .route("/releases/uploads", post(publish::upload_link))
        .route(
            "/releases/{id}",
            delete(publish::unregister).patch(publish::edit),
        )
}
