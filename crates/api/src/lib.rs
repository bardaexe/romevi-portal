// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The ROME VI portal API. See `docs/api.md` for the endpoints and `docs/security.md` for the
//! design of sessions, license leases and asset protection.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod app;
pub mod features;
pub mod identity;
pub mod platform;
pub mod state;

pub use app::{router, serve};

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("../../migrations");
