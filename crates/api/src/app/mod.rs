// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The application: the only part that knows every feature. The router (where each feature is
//! mounted), serving, the command line, the housekeeping and the middleware; the features' own
//! tables (`CLEANUP`, `CSRF_EXEMPT`) are collected here, never written here.

pub mod cli;
pub mod jobs;
pub mod middleware;
mod router;
mod serve;

pub use router::router;
pub use serve::serve;
