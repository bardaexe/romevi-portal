// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What every scenario uses: the environment, the client, the fakes and shared steps.

mod client;
mod env;
mod oauth;
mod people;
mod pictures;
mod servers;
mod stream;

pub use client::*;
pub use env::*;
pub use oauth::*;
pub use people::*;
pub use pictures::*;
pub use servers::*;
pub use stream::*;

pub use axum::Router;
pub use axum::body::Body;
pub use axum::http::{HeaderMap, Method, Request, StatusCode};
pub use base64::Engine;
pub use http_body_util::BodyExt;
pub use postgresql_embedded::PostgreSQL;
pub use romevi_portal_api::platform::config::Config;
pub use romevi_portal_api::platform::mail::{Mail, Mailer};
pub use romevi_portal_api::state::AppState;
pub use serde_json::{Value, json};
pub use std::io::Write;
pub use std::sync::{Arc, Mutex};
pub use tower::ServiceExt;
