// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The docs in use, where every request reaches them (`AppState::docs`).

use std::path::Path;
use std::sync::{Arc, PoisonError, RwLock};

use super::files::Content;
use super::model::Docs;

/// The docs in use: empty until the first load, then the latest the docs site published. Cheap
/// to clone; every clone holds the same docs, so a swap is seen by all. Hold what
/// [`Library::current`] gives for the whole of a request, so that a swap meanwhile cannot mix two
/// versions in one answer.
#[derive(Clone)]
pub struct Library(Arc<RwLock<Arc<Docs>>>);

impl Default for Library {
    fn default() -> Self {
        Self::with(Docs::from_content(&Content::default()))
    }
}

impl Library {
    pub fn with(docs: impl Into<Arc<Docs>>) -> Self {
        Self(Arc::new(RwLock::new(docs.into())))
    }

    /// The docs in use now.
    pub fn current(&self) -> Arc<Docs> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Puts `docs` in use; requests already running keep the ones they took.
    pub fn set(&self, docs: impl Into<Arc<Docs>>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = docs.into();
    }

    /// Reads a romevi-docs checkout (`content/` and `pages/`) and puts it in use: for
    /// `PORTAL_DOCS_DIR` and for tests.
    pub fn load_dir(&self, directory: &Path) -> anyhow::Result<()> {
        self.set(Docs::read_dir(directory)?);
        Ok(())
    }
}
