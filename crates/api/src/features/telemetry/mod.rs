// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Player telemetry: what each player's game records for future anti-cheat work (positions,
//! actions, shots, hits, damage and deaths, the server's decisions), sent by ROME VI's own code
//! in the game straight to the portal as the signed-in player, never through the game server.
//! `docs/telemetry.md` has the wire format ([`wire`]) and what the launcher and the game do.
//!
//! - `POST /launcher/telemetry {server}` (launcher access token) → a telemetry token for the
//!   signed-in player on one server: Ed25519-signed by the portal, an hour long, good for
//!   nothing but sending that player's telemetry. The launcher hands it to the game it started.
//! - `POST /telemetry/batches` (`Authorization: Bearer <telemetry token>`, a zstd-compressed
//!   batch) → `202`. Checked and buffered ([`Telemetry`]); never waits on storage. The buffer
//!   is written to the bucket as Parquet ([`file`]).
//!
//! Without the `TELEMETRY_S3_*` configuration both answer `503 telemetry_disabled`.

mod buffer;
pub mod file;
mod model;
mod routes;
mod store;
pub mod wire;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::post;

use crate::platform::http::csrf::Exempt;
use crate::state::AppState;

pub use buffer::*;
pub use routes::account_deleted;

/// The game sends its batches with a telemetry token.
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Path("/api/v1/telemetry/batches")];

/// `/telemetry`.
pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/batches",
        // Room for the body itself; its own limit is checked with a clear answer.
        post(routes::ingest).layer(DefaultBodyLimit::max(MAX_BODY + 1)),
    )
}

/// The launcher's route, under `/launcher`.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/telemetry", post(routes::token))
}
