// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Who is asking. Each way to be someone lives here, apart from the features that accept it:
//!
//! - a browser session (cookie): [`Auth`], [`MaybeAuth`];
//! - the launcher (OAuth access token): [`LauncherAuth`];
//! - either of the two: [`Viewer`], [`MaybeViewer`];
//! - a handler mounted twice, once for each: generic over [`Asker`];
//! - a game server (license key): [`License`];
//! - release tooling (release token): [`ReleaseTool`].

pub mod asker;
pub mod audit;
pub mod confirmed;
pub mod launcher_token;
pub mod license;
pub mod license_cache;
pub mod release_token;
pub mod session;
pub mod user;
pub mod viewer;

pub use asker::Asker;
pub use audit::audit;
pub use launcher_token::LauncherAuth;
pub use license::License;
pub use license_cache::LicenseCache;
pub use release_token::ReleaseTool;
pub use session::{Auth, MaybeAuth};
pub use user::{Privacy, USER_COLUMNS, User, role};
pub use viewer::{MaybeViewer, Viewer};
