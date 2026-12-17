// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The documentation, as the docs site publishes it: the guides, the reference (classes and their
//! members, natives included) and the game catalog. The API reads it at the start and keeps it
//! current ([`content`]), parses it into [`Docs`] ([`model`]) and holds the docs in use in a
//! [`Library`] (`AppState::docs`): each request takes the current docs and keeps them to its end,
//! and a new version is swapped in whole. Two things answer from it: the MCP server at `/mcp`
//! ([`mcp`]) and the catalog search at `/api/v1/catalog` (`catalog_api`).
//!
//! What is returned stands on its own: the reference's own repository paths (`defined_in`,
//! `docs_page`) are dropped, and a guide's links to other guides become the docs site's
//! addresses.

pub mod catalog;
mod catalog_api;
pub mod content;
pub mod files;
pub mod hashes;
pub mod library;
pub mod links;
pub mod mcp;
pub mod model;
pub mod render;
pub mod search;

use crate::platform::http::csrf::Exempt;

pub use catalog_api::routes;
pub use content::start;
pub use files::Content;
pub use hashes::{joaat, model_key};
pub use library::Library;
pub use mcp::service as mcp_service;
pub use model::Docs;

/// The MCP server reads no cookie and changes nothing.
pub const CSRF_EXEMPT: &[Exempt] = &[Exempt::Path("/mcp")];

/// The romevi-docs checkout the tests read: `PORTAL_DOCS_DIR`, else the one beside
/// romevi-portal.
#[cfg(test)]
pub(crate) fn checkout() -> std::path::PathBuf {
    std::env::var_os("PORTAL_DOCS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../romevi-docs").into())
}

/// The checkout's docs, read once for the unit tests.
#[cfg(test)]
pub(crate) fn for_tests() -> std::sync::Arc<Docs> {
    static LOADED: std::sync::LazyLock<std::sync::Arc<Docs>> = std::sync::LazyLock::new(|| {
        let directory = checkout();
        let docs = Docs::read_dir(&directory).unwrap_or_else(|error| {
            panic!(
                "the tests need romevi-docs checked out beside romevi-portal, or PORTAL_DOCS_DIR: {}: {error:#}",
                directory.display()
            )
        });
        std::sync::Arc::new(docs)
    });
    LOADED.clone()
}
