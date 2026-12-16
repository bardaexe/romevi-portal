// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The documentation parsed: the guides with their parts, the reference's entries, the natives,
//! and the catalog, with the lookups by path, id and name. [`Docs::from_content`] reads each part
//! of the content on its own; what is missing or unreadable is left empty.

pub mod guides;
pub mod natives;
pub mod reference;

use std::collections::HashMap;
use std::path::Path;

use serde_json::Value;

pub use guides::{Guide, Part};
pub use natives::Native;
pub use reference::{Entry, KINDS};

use super::catalog::Catalog;
use super::files::Content;

pub struct Docs {
    pub guides: Vec<Guide>,
    pub(super) parts: Vec<Part>,
    pub entries: Vec<Entry>,
    by_id: HashMap<String, usize>,
    pub natives: Vec<Native>,
    native_by_name: HashMap<String, usize>,
    native_by_hash: HashMap<String, usize>,
    pub game_build: String,
    pub commit: Option<String>,
    /// When the content was copied in (`SOURCE.json`).
    pub synced_at: Option<String>,
    /// The docs site's version of the content (`version.json`); None when read from a folder.
    pub version: Option<String>,
    pub catalog: Option<Catalog>,
}

/// A string field of a JSON value, or empty.
pub fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

impl Docs {
    /// Parses the content: the guides with the site's own pages in the sidebar's order, the
    /// reference, the natives, the source and the catalog.
    pub fn from_content(content: &Content) -> Docs {
        let (guides, parts) = guides::read(content);
        let reference = reference::parse(content.reference.as_deref());
        let (entries, by_id) = reference::read(&reference);
        let natives::Index {
            natives,
            by_name: native_by_name,
            by_hash: native_by_hash,
        } = natives::read(&reference);
        let source: Value = content
            .source
            .as_deref()
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        let field = |key: &str| source.get(key).and_then(Value::as_str).map(str::to_owned);
        Docs {
            guides,
            parts,
            entries,
            by_id,
            natives,
            native_by_name,
            native_by_hash,
            game_build: text_of(&reference, "game_build"),
            commit: field("commit"),
            synced_at: field("synced_at"),
            version: content.version.clone(),
            catalog: content.catalog.as_deref().and_then(|c| {
                Catalog::parse(
                    c,
                    content.objects.as_deref(),
                    content.object_keys.as_deref(),
                )
            }),
        }
    }

    /// Reads a romevi-docs checkout (`content/` and `pages/`); an error when it holds no guides.
    pub fn read_dir(dir: &Path) -> anyhow::Result<Docs> {
        let docs = Docs::from_content(&Content::read_dir(dir)?);
        if docs.guides.is_empty() {
            anyhow::bail!("{} holds no guides (content/site/*.md)", dir.display());
        }
        Ok(docs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::docs::for_tests;
    use crate::features::docs::render::entry_summary;

    #[test]
    fn empty_content_makes_empty_docs() {
        let docs = Docs::from_content(&Content::default());
        assert!(docs.guides.is_empty() && docs.entries.is_empty() && docs.natives.is_empty());
        assert!(docs.catalog.is_none() && docs.version.is_none() && docs.commit.is_none());
        assert!(docs.guide("index").is_none());
        assert!(docs.search("player", None, None, 10).is_empty());
    }

    #[test]
    fn guides_are_found_by_old_and_new_addresses() {
        let content = Content {
            guides: vec![(
                "owners/install.md".to_owned(),
                "---\ntitle: Install\naudience: owners\n---\n# Install\n\nSee [home](../index.md).\n"
                    .to_owned(),
            )],
            pages: vec![("ai.md".to_owned(), "---\ntitle: AI\n---\nHi\n".to_owned())],
            ..Content::default()
        };
        let docs = Docs::from_content(&content);
        for path in [
            "owners/install",
            "/docs/owners/install",
            "https://docs.romevi.net/owners/install#ports",
            "https://portal.romevi.net/docs/owners/install",
            "romevi://docs/owners/install",
        ] {
            let guide = docs.guide(path).unwrap_or_else(|| panic!("{path}"));
            assert_eq!(guide.url(), "https://docs.romevi.net/owners/install");
        }
        assert!(
            docs.guide("owners/install")
                .unwrap()
                .body
                .contains("(https://docs.romevi.net/)")
        );
        let ai = docs
            .guide("https://portal.romevi.net/docs/ai")
            .expect("the site's own page");
        assert_eq!(ai.audience, "all");
    }

    #[test]
    fn the_docs_load() {
        let docs = for_tests();
        assert!(docs.guides.len() > 30, "guides: {}", docs.guides.len());
        assert!(docs.guides.iter().any(|g| g.path.is_empty()), "a home page");
        assert!(docs.entries.len() > 300, "entries: {}", docs.entries.len());
        assert!(docs.natives.len() > 5000, "natives: {}", docs.natives.len());
        assert!(docs.namespaces().len() > 40);
        // Every kind of schema 2 has entries, and the old ones are gone.
        for kind in KINDS {
            assert!(
                docs.entries.iter().any(|e| e.kind == kind),
                "no entry of kind {kind}"
            );
        }
        assert!(
            !docs
                .entries
                .iter()
                .any(|e| e.kind == "legacy" || e.kind == "ingame" || e.kind == "old_class"),
            "an old kind"
        );
        let get = docs.entry("ref:function/Player.Get").expect("Player.Get");
        assert_eq!(get.class.as_deref(), Some("Player"));
        assert_eq!(get.name, "Player.Get");
        let n = docs.native("GET_ENTITY_HEALTH").expect("native");
        assert_eq!(
            (n.namespace.as_str(), n.domain.as_str()),
            ("ENTITY", "Entity")
        );
    }

    #[test]
    fn nothing_returned_names_a_repository_file() {
        let docs = for_tests();
        for e in &docs.entries {
            let json = e.value.to_string();
            assert!(!json.contains("\"defined_in\""), "{}", e.id);
            let text = entry_summary(&docs, e);
            for path in [
                "crates/",
                ".api.toml",
                "docs/api/",
                "docs/site/",
                "README.md",
            ] {
                assert!(!text.contains(path), "{} names {path}", e.id);
            }
        }
        for n in docs.natives.iter().take(50) {
            assert!(n.value.get("docs_page").is_none(), "{}", n.name);
        }
        for g in &docs.guides {
            assert!(
                !g.body.contains(".md)") && !g.body.contains(".md#"),
                "a relative link left in {}",
                g.path
            );
        }
    }
}
