// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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
    /// Reference ids that are gone, each with the id that took its place.
    aliases: HashMap<String, String>,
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
            .and_then(|text| serde_json::from_str(text).ok())
            .unwrap_or_default();
        let field = |key: &str| source.get(key).and_then(Value::as_str).map(str::to_owned);
        Docs {
            guides,
            parts,
            entries,
            by_id,
            aliases: reference::aliases(content.aliases.as_deref()),
            natives,
            native_by_name,
            native_by_hash,
            game_build: text_of(&reference, "game_build"),
            commit: field("commit"),
            synced_at: field("synced_at"),
            version: content.version.clone(),
            catalog: content.catalog.as_deref().and_then(|catalog| {
                Catalog::parse(
                    catalog,
                    content.objects.as_deref(),
                    content.object_keys.as_deref(),
                )
                .map(|catalog| catalog.with_animations(content.animations.as_deref()))
            }),
        }
    }

    /// Reads a romevi-docs checkout (`content/` and `pages/`); an error when it holds no guides.
    pub fn read_dir(directory: &Path) -> anyhow::Result<Docs> {
        let docs = Docs::from_content(&Content::read_dir(directory)?);
        if docs.guides.is_empty() {
            anyhow::bail!(
                "{} holds no guides (content/site/*.md)",
                directory.display()
            );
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
        let assistant = docs
            .guide("https://portal.romevi.net/docs/ai")
            .expect("the site's own page");
        assert_eq!(assistant.audience, "all");
    }

    #[test]
    fn the_docs_load() {
        let docs = for_tests();
        assert!(docs.guides.len() > 30, "guides: {}", docs.guides.len());
        assert!(
            docs.guides.iter().any(|guide| guide.path.is_empty()),
            "a home page"
        );
        assert!(docs.entries.len() > 300, "entries: {}", docs.entries.len());
        assert!(docs.natives.len() > 5000, "natives: {}", docs.natives.len());
        assert!(docs.namespaces().len() > 40);
        // Every kind has entries, and the old ones are gone.
        for kind in KINDS {
            assert!(
                docs.entries.iter().any(|entry| entry.kind == kind),
                "no entry of kind {kind}"
            );
        }
        assert!(
            !docs.entries.iter().any(|entry| entry.kind == "legacy"
                || entry.kind == "ingame"
                || entry.kind == "old_class"),
            "an old kind"
        );
        let get = docs.entry("ref:function/Player.Get").expect("Player.Get");
        assert_eq!(get.class.as_deref(), Some("Player"));
        assert_eq!(get.name, "Player.Get");
        let native = docs.native("GET_ENTITY_HEALTH").expect("native");
        assert_eq!(
            (native.namespace.as_str(), native.domain.as_str()),
            ("ENTITY", "Entity")
        );
    }

    #[test]
    fn a_gone_id_finds_the_entry_that_took_its_place() {
        let content = Content {
            reference: Some(
                r#"{"schema": 3, "commands": [{"id": "ref:command/sv_hostname", "summary": "The name."}]}"#
                    .to_owned(),
            ),
            aliases: Some(
                r#"{"aliases": {"ref:command/hostname": "ref:command/sv_hostname", "ref:command/gone": "ref:command/missing"}}"#
                    .to_owned(),
            ),
            ..Content::default()
        };
        let docs = Docs::from_content(&content);
        let entry = docs.entry("ref:command/hostname").expect("by its alias");
        assert_eq!(entry.id, "ref:command/sv_hostname");
        assert_eq!(
            docs.renamed("ref:command/hostname"),
            Some("ref:command/sv_hostname")
        );
        assert_eq!(docs.renamed("ref:command/sv_hostname"), None);
        assert!(
            docs.entry("ref:command/gone").is_none(),
            "an alias to nothing"
        );
    }

    #[test]
    fn nothing_returned_names_a_repository_file() {
        let docs = for_tests();
        for entry in &docs.entries {
            let json = entry.value.to_string();
            assert!(!json.contains("\"defined_in\""), "{}", entry.id);
            let text = entry_summary(&docs, entry);
            for path in [
                "crates/",
                ".api.toml",
                "docs/api/",
                "docs/site/",
                "README.md",
            ] {
                assert!(!text.contains(path), "{} names {path}", entry.id);
            }
        }
        for native in docs.natives.iter().take(50) {
            assert!(native.value.get("docs_page").is_none(), "{}", native.name);
        }
        for guide in &docs.guides {
            assert!(
                !guide.body.contains(".md)") && !guide.body.contains(".md#"),
                "a relative link left in {}",
                guide.path
            );
        }
    }
}
