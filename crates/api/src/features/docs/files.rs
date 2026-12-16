// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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
}

/// Every `.md` file under `base`, by its path under `base` with `/`, in path order, its line
/// ends made LF (as the docs site does).
fn markdown(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) -> anyhow::Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| dir.display().to_string()),
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            markdown(&path, base, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            let name = path
                .strip_prefix(base)
                .context("a file under its folder")?
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path)
                .with_context(|| path.display().to_string())?
                .replace("\r\n", "\n");
            out.push((name, text));
        }
    }
    Ok(())
}

/// A file's text, or None when it is not there.
fn optional(path: &Path) -> anyhow::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

impl Content {
    /// Reads a romevi-docs checkout: `content/site/**.md`, `content/nav.json`,
    /// `content/romevi-api.json`, `content/SOURCE.json`, `content/catalog/catalog.json`,
    /// `content/catalog/objects.txt`, `content/catalog/objects-keys.json` and `pages/*.md`.
    pub fn read_dir(dir: &Path) -> anyhow::Result<Content> {
        let content = dir.join("content");
        if !content.is_dir() {
            bail!(
                "{} is not a romevi-docs checkout: no content folder",
                dir.display()
            );
        }
        let site = content.join("site");
        let pages = dir.join("pages");
        let catalog = content.join("catalog");
        let mut out = Content::default();
        markdown(&site, &site, &mut out.guides)?;
        markdown(&pages, &pages, &mut out.pages)?;
        out.nav = optional(&content.join("nav.json"))?;
        out.reference = optional(&content.join("romevi-api.json"))?;
        out.source = optional(&content.join("SOURCE.json"))?;
        out.catalog = optional(&catalog.join("catalog.json"))?;
        out.objects = optional(&catalog.join("objects.txt"))?;
        out.object_keys = optional(&catalog.join("objects-keys.json"))?;
        Ok(out)
    }
}
