// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The documentation's MCP server at `/mcp`: read-only, no sign-in, Streamable HTTP (`rmcp`, the
//! official SDK), stateless so any instance answers any request. Tools search and read the
//! guides, the reference, the natives and the game catalog; the guides are resources too; two
//! prompts start common jobs. Each call answers from the docs in use when it starts. The caller
//! rate-limits it (`limits.mcp`).

mod prompts;
mod resources;
mod server;
mod tools;

pub use server::{DocsServer, INSTRUCTIONS, service};
pub use tools::{
    GetCatalogArgs, GetNativeArgs, GetPageArgs, GetReferenceArgs, ListReferenceArgs,
    SearchDocsArgs, SearchNativesArgs,
};

#[cfg(test)]
mod tests;
