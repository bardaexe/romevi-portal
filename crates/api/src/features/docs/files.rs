// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The documentation's files as they are: what the docs site's content file holds, and what a
//! romevi-docs checkout holds on disk.

use std::path::Path;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};

/// The documentation's files as they are: what the docs site's content file holds, and what
/// [`Content::read_dir`] reads from a checkout. Every field may be missing.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Content {
    /// The docs site's version of it; None from a folder.
    pub version: Option<String>,
    /// `content/site/**.md`: the path under `site` with `/`, and the Markdown (LF).
    pub guides: Vec<(String, String)>,
    /// `pages/*.md`: the docs site's own pages.
    pub pages: Vec<(String, String)>,
    /// `content/nav.json`.
    pub nav: Option<String>,
    /// `content/romevi-api.json`.
    pub reference: Option<String>,
    /// `content/SOURCE.json`.
    pub source: Option<String>,
    /// `content/catalog/catalog.json`.
    pub catalog: Option<String>,
    /// `content/catalog/objects.txt`.
    pub objects: Option<String>,
    /// `content/catalog/objects-keys.json`.
    pub object_keys: Option<String>,
    /// `content/catalog/animations.txt`: the clip dictionaries and their clips. Missing before
    /// the docs site sent it.
    pub animations: Option<String>,
    /// `shared/reference-aliases.json`: the reference ids that are gone, each with the id that
    /// took its place (`{"aliases": {"<old id>": "<new id>"}}`). Missing before the docs site
    /// sent it (reference schema 2).
    pub aliases: Option<String>,
}

/// Every `.md` file under `base`, by its path under `base` with `/`, in path order, its line
/// ends made LF (as the docs site does).
fn markdown(
    directory: &Path,
    base: &Path,
    result: &mut Vec<(String, String)>,
) -> anyhow::Result<()> {
    let entries = match std::fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| directory.display().to_string()),
    };
    let mut paths: Vec<_> = entries
        .flatten()
        .map(|dir_entry| dir_entry.path())
        .collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            markdown(&path, base, result)?;
        } else if path.extension().is_some_and(|extension| extension == "md") {
            let name = path
                .strip_prefix(base)
                .context("a file under its folder")?
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path)
                .with_context(|| path.display().to_string())?
                .replace("\r\n", "\n");
            result.push((name, text));
        }
    }
    Ok(())
}

/// A file's text, or None when it is not there.
fn optional(path: &Path) -> anyhow::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| path.display().to_string()),
    }
}

impl Content {
    /// Reads a romevi-docs checkout: `content/site/**.md`, `content/nav.json`,
    /// `content/romevi-api.json`, `content/SOURCE.json`, `content/catalog/catalog.json`,
    /// `content/catalog/objects.txt`, `content/catalog/objects-keys.json`,
    /// `content/catalog/animations.txt`, `pages/*.md` and
    /// `shared/reference-aliases.json`.
    pub fn read_dir(directory: &Path) -> anyhow::Result<Content> {
        let content = directory.join("content");
        if !content.is_dir() {
            bail!(
                "{} is not a romevi-docs checkout: no content folder",
                directory.display()
            );
        }
        let site = content.join("site");
        let pages = directory.join("pages");
        let catalog = content.join("catalog");
        let mut result = Content::default();
        markdown(&site, &site, &mut result.guides)?;
        markdown(&pages, &pages, &mut result.pages)?;
        result.nav = optional(&content.join("nav.json"))?;
        result.reference = optional(&content.join("romevi-api.json"))?;
        result.source = optional(&content.join("SOURCE.json"))?;
        result.catalog = optional(&catalog.join("catalog.json"))?;
        result.objects = optional(&catalog.join("objects.txt"))?;
        result.object_keys = optional(&catalog.join("objects-keys.json"))?;
        result.animations = optional(&catalog.join("animations.txt"))?;
        result.aliases = optional(&directory.join("shared").join("reference-aliases.json"))?;
        Ok(result)
    }
}
