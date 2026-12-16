// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The guides and the docs site's own pages: their front matter, their Markdown with links made
//! absolute, the sidebar's order, and their parts for search.

use std::collections::HashMap;

use serde_json::Value;

use super::Docs;
use crate::features::docs::files::Content;
use crate::features::docs::links::{OLD_SITE, SITE, absolute_links, guide_path, slugify};

/// A guide: romevi-server's docs/site, or one of the docs site's own pages.
pub struct Guide {
    /// `owners/install`; `` for the home page.
    pub path: String,
    pub title: String,
    pub description: String,
    pub audience: String,
    pub section: String,
    /// The Markdown after the front matter, its links to other guides made absolute.
    pub body: String,
}

impl Guide {
    pub fn url(&self) -> String {
        if self.path.is_empty() {
            format!("{SITE}/")
        } else {
            format!("{SITE}/{}", self.path)
        }
    }

    /// The resource address: `romevi://docs/owners/install`, `romevi://docs/index` for home.
    pub fn uri(&self) -> String {
        format!(
            "romevi://docs/{}",
            if self.path.is_empty() {
                "index"
            } else {
                &self.path
            }
        )
    }
}

/// A part of a guide under an `##`/`###` heading, for search.
pub struct Part {
    pub guide: usize,
    pub heading: String,
    pub anchor: String,
    pub text: String,
}

/// The guides and the site's own pages, in the sidebar's order where `nav.json` gives one, and
/// their parts.
pub fn read(content: &Content) -> (Vec<Guide>, Vec<Part>) {
    let mut guides: Vec<Guide> = content
        .guides
        .iter()
        .map(|(file, source)| guide(file, source, false))
        .chain(
            content
                .pages
                .iter()
                .map(|(file, source)| guide(file, source, true)),
        )
        .collect();
    if let Some(order) = nav_order(content.nav.as_deref()) {
        guides.sort_by_key(|g| {
            order
                .iter()
                .position(|p| *p == g.path)
                .unwrap_or(usize::MAX)
        });
    }
    let parts = guides
        .iter()
        .enumerate()
        .flat_map(|(i, g)| split_parts(i, &g.body))
        .collect();
    (guides, parts)
}

/// One guide from its file; `own` for one of the site's own pages, which are for everyone.
fn guide(file: &str, source: &str, own: bool) -> Guide {
    let (meta, body) = front_matter(source);
    let get = |k: &str| meta.get(k).cloned().unwrap_or_default();
    let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
    Guide {
        path: guide_path(file),
        title: get("title"),
        description: get("description"),
        audience: if own {
            "all".to_owned()
        } else {
            get("audience")
        },
        section: get("section"),
        body: absolute_links(body, dir),
    }
}

/// The guides' paths in the sidebar's order (`nav.json`), if it reads.
fn nav_order(nav: Option<&str>) -> Option<Vec<String>> {
    let nav: Value = serde_json::from_str(nav?).ok()?;
    let mut order = Vec::new();
    for item in nav.as_array().into_iter().flatten() {
        if let Some(p) = item.get("path").and_then(Value::as_str) {
            order.push(guide_path(p));
        }
        let sections = item.get("sections").and_then(Value::as_array);
        for s in sections.into_iter().flatten() {
            let pages = s.get("pages").and_then(Value::as_array);
            order.extend(
                pages
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(guide_path),
            );
        }
    }
    Some(order)
}

fn front_matter(source: &str) -> (HashMap<String, String>, &str) {
    let mut meta = HashMap::new();
    let Some(rest) = source.strip_prefix("---\n") else {
        return (meta, source);
    };
    let Some(end) = rest.find("\n---\n") else {
        return (meta, source);
    };
    for line in rest[..end].lines() {
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v);
            meta.insert(k.trim().to_owned(), v.to_owned());
        }
    }
    (meta, &rest[end + 5..])
}

/// Markdown to searchable text: code blocks dropped, link targets and emphasis marks removed.
pub(super) fn plain(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find("](") {
            out.push_str(&rest[..start]);
            match rest[start..].find(')') {
                Some(end) => rest = &rest[start + end + 1..],
                None => {
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out.push(' ');
    }
    out.replace(['`', '*', '[', '|', '#'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_parts(guide: usize, body: &str) -> Vec<Part> {
    let mut parts = vec![Part {
        guide,
        heading: String::new(),
        anchor: String::new(),
        text: String::new(),
    }];
    let mut fenced = false;
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut buffer = String::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let heading = if fenced {
            None
        } else {
            line.strip_prefix("### ")
                .or_else(|| line.strip_prefix("## "))
                .or_else(|| line.strip_prefix("#### "))
        };
        if let Some(heading) = heading {
            if let Some(last) = parts.last_mut() {
                last.text = plain(&buffer);
            }
            buffer.clear();
            let text = heading.replace('`', "");
            let base = slugify(&text);
            let n = seen.entry(base.clone()).or_insert(0);
            let anchor = if *n == 0 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            *n += 1;
            parts.push(Part {
                guide,
                heading: text,
                anchor,
                text: String::new(),
            });
        } else if !line.starts_with("# ") {
            buffer.push_str(line);
            buffer.push('\n');
        }
    }
    if let Some(last) = parts.last_mut() {
        last.text = plain(&buffer);
    }
    parts
}

impl Docs {
    /// A guide by `owners/install`, `owners/install.md`, `/owners/install`, its full
    /// address or its resource address; `` or `index` for the home page.
    pub fn guide(&self, path: &str) -> Option<&Guide> {
        let mut p = path.trim();
        for prefix in [SITE, OLD_SITE, "romevi://docs", "/docs", "docs"] {
            p = p.strip_prefix(prefix).unwrap_or(p);
        }
        let p = p.split('#').next().unwrap_or_default().trim_matches('/');
        let p = guide_path(p);
        self.guides.iter().find(|g| g.path == p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_becomes_plain_text() {
        assert_eq!(
            plain("See [`Player.Get`](ref:function/Player.Get) **now**.\n```lua\nx()\n```"),
            "See Player.Get now."
        );
    }
}
