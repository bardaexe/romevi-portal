// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Search, ranked like the website's (romevi-docs' `src/docs/search.ts`): the whole query as a
//! title, then as its start, then inside it, then every word somewhere, title words counting
//! most.

use serde::Serialize;

use super::links::{SITE, native_name, ref_url};
use super::model::{Docs, Native};
use super::render::signature;

impl Docs {
    /// Guides (by part), reference entries and natives matching a query, best first; only
    /// guides for `audience` and entries of `kind` when given.
    pub fn search(
        &self,
        query: &str,
        audience: Option<&str>,
        kind: Option<&str>,
        limit: usize,
    ) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let wants =
            |k: &str| kind.is_none_or(|want| want == k || (want == "guide" && k == "section"));
        let mut hits = Vec::new();
        if wants("guide") {
            hits.extend(self.guide_hits(&q, audience));
        }
        if audience.is_none_or(|a| a == "developers" || a == "owners") {
            hits.extend(self.entry_hits(&q, &wants));
            if wants("native") {
                hits.extend(self.native_hits(query, &q, limit));
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.title.cmp(&b.title)));
        hits.truncate(limit);
        hits
    }

    /// The guides' parts that match: a guide by its title, a section by its heading.
    fn guide_hits(&self, q: &str, audience: Option<&str>) -> Vec<Hit> {
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut hits = Vec::new();
        for part in &self.parts {
            let guide = &self.guides[part.guide];
            if let Some(a) = audience
                && guide.audience != a
                && guide.audience != "all"
            {
                continue;
            }
            let (title, detail, k) = if part.heading.is_empty() {
                (&guide.title, &guide.description, "guide")
            } else {
                (&part.heading, &guide.title, "section")
            };
            let score = score_text(q, &words, title, detail, &part.text);
            if score <= 0.0 {
                continue;
            }
            let url = if part.anchor.is_empty() {
                guide.url()
            } else {
                format!("{}#{}", guide.url(), part.anchor)
            };
            let path = if guide.path.is_empty() {
                "index"
            } else {
                &guide.path
            };
            hits.push(Hit {
                id: format!("page:{path}"),
                kind: k.to_owned(),
                title: if k == "section" {
                    format!("{} › {}", guide.title, part.heading)
                } else {
                    guide.title.clone()
                },
                url,
                snippet: snippet(&part.text, &words, detail),
                score: score + if k == "guide" { 40.0 } else { 12.0 },
            });
        }
        hits
    }

    /// The reference entries of the kinds wanted that match. `Player:SetHealth` and
    /// `Player.SetHealth` find the same entry.
    fn entry_hits(&self, q: &str, wants: &dyn Fn(&str) -> bool) -> Vec<Hit> {
        let qn = q.replace(':', ".");
        let wn: Vec<&str> = qn.split_whitespace().collect();
        self.entries
            .iter()
            .filter(|e| wants(&e.kind))
            .filter_map(|e| {
                let title = e.name.replace(':', ".");
                let score = score_text(&qn, &wn, &title, &e.summary, &e.text);
                (score > 0.0).then(|| Hit {
                    id: e.id.clone(),
                    kind: e.kind.clone(),
                    title: e.name.clone(),
                    url: ref_url(&e.id),
                    snippet: e.summary.replace('`', ""),
                    score: score + 25.0,
                })
            })
            .collect()
    }

    /// The natives that match, as hits.
    fn native_hits(&self, query: &str, q: &str, limit: usize) -> Vec<Hit> {
        let words: Vec<&str> = q.split_whitespace().collect();
        self.search_natives(query, None, false, limit)
            .into_iter()
            .map(|(i, _)| {
                let n = &self.natives[i];
                Hit {
                    id: format!("ref:native/{}", n.name),
                    kind: "native".to_owned(),
                    title: n.name.clone(),
                    url: format!("{SITE}/natives/{}", n.name),
                    snippet: format!("Native.{} · {} · {}", n.domain, n.hash, signature(n)),
                    score: n_score(n, q, &words) + 8.0,
                }
            })
            .collect()
    }

    /// Natives matching a query (name, older name, words, or a hash prefix), best first.
    pub fn search_natives(
        &self,
        query: &str,
        namespace: Option<&str>,
        documented_only: bool,
        limit: usize,
    ) -> Vec<(usize, f64)> {
        let q = native_name(query).to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut out: Vec<(usize, f64)> = self
            .natives
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                namespace.is_none_or(|ns| {
                    let ns = ns.trim();
                    let ns = ns.strip_prefix("Native.").unwrap_or(ns);
                    n.namespace.eq_ignore_ascii_case(ns)
                }) && (!documented_only || n.documented)
            })
            .filter_map(|(i, n)| {
                let score = if q.is_empty() {
                    1.0
                } else {
                    n_score(n, &q, &words)
                };
                (score > 0.0).then_some((i, score))
            })
            .collect();
        out.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(self.natives[a.0].name.cmp(&self.natives[b.0].name))
        });
        out.truncate(limit);
        out
    }
}

#[derive(Debug, Serialize)]
pub struct Hit {
    /// `ref:<kind>/<name>` for the reference, `page:<path>` for a guide.
    pub id: String,
    pub kind: String,
    pub title: String,
    pub url: String,
    pub snippet: String,
    #[serde(skip)]
    pub score: f64,
}

fn score_text(q: &str, words: &[&str], title: &str, detail: &str, text: &str) -> f64 {
    let t = title.to_lowercase();
    if t == q {
        return 1000.0;
    }
    if t.starts_with(q) {
        return 700.0 - t.len().min(200) as f64;
    }
    if t.contains(q) {
        return 500.0 - t.len().min(200) as f64;
    }
    let d = detail.to_lowercase();
    let x = text.to_lowercase();
    let mut score = 0.0;
    for w in words {
        if t.contains(w) {
            score += 60.0;
        } else if d.contains(w) {
            score += 20.0;
        } else if x.contains(w) {
            score += 8.0;
        } else {
            return 0.0;
        }
    }
    score
}

fn n_score(n: &Native, q: &str, words: &[&str]) -> f64 {
    let name = n.name.to_lowercase();
    if let Some(hex) = q.strip_prefix("0x")
        && !hex.is_empty()
        && hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        let h = n.hash.to_lowercase();
        return if h == format!("0x{hex:0>16}") {
            1000.0
        } else if h[2..].starts_with(hex) {
            300.0
        } else {
            0.0
        };
    }
    // One spelling: the game's name (or an older one), whole or by its words.
    let mut score = if name == q {
        1000.0
    } else if name.starts_with(q) {
        650.0 - name.len() as f64
    } else if n.key.contains(q) {
        450.0 - name.len() as f64
    } else if words.iter().all(|w| n.key.contains(w)) {
        40.0 * words.len() as f64 - name.len() as f64 / 10.0
    } else {
        0.0
    };
    if score > 0.0 {
        if n.documented {
            score += 6.0;
        }
        if n.refused.is_some() {
            score -= 20.0;
        }
    }
    score
}

fn snippet(text: &str, words: &[&str], fallback: &str) -> String {
    let lower = text.to_lowercase();
    let Some(at) = words.iter().filter_map(|w| lower.find(w)).min() else {
        return if fallback.is_empty() {
            text.chars().take(200).collect()
        } else {
            fallback.to_owned()
        };
    };
    let start = text[..at]
        .char_indices()
        .rev()
        .nth(60)
        .map_or(0, |(i, _)| i);
    let s: String = text[start..].chars().take(220).collect();
    format!("{}{s}…", if start > 0 { "…" } else { "" })
}

#[cfg(test)]
mod tests {
    use crate::features::docs::for_tests;

    #[test]
    fn search_finds_guides_reference_and_natives() {
        let docs = for_tests();
        let hits = docs.search("Player.Get", None, None, 10);
        assert_eq!(hits[0].id, "ref:function/Player.Get");
        let hits = docs.search("player:SetHealth", None, None, 10);
        assert_eq!(hits[0].id, "ref:method/Player:SetHealth");
        let hits = docs.search("Player.SetHealth", None, Some("method"), 10);
        assert_eq!(hits[0].id, "ref:method/Player:SetHealth");
        let hits = docs.search("Player", None, Some("class"), 10);
        assert_eq!(hits[0].id, "ref:class/Player");
        let hits = docs.search("install", Some("owners"), Some("guide"), 10);
        assert!(
            hits.iter().any(|h| h.id == "page:owners/install"),
            "{hits:?}"
        );
        let hits = docs.search("entity health", None, Some("native"), 10);
        assert!(
            hits.iter().any(|h| h.title == "GET_ENTITY_HEALTH"),
            "{hits:?}"
        );
        assert!(hits.iter().all(|h| h.snippet.starts_with("Native.")));
        assert!(docs.search("", None, None, 10).is_empty());
    }
}

#[cfg(test)]
mod cost {
    use std::time::Instant;

    /// What one search costs on the real content: run by hand (`--ignored --nocapture`), it
    /// prints and checks nothing.
    #[test]
    #[ignore = "a measurement, run by hand"]
    fn search_cost() {
        let docs = crate::features::docs::for_tests();
        let queries = [
            "player",
            "set health",
            "vehicle door lock",
            "zzzz nothing",
            "0x1234",
        ];
        for q in queries {
            let start = Instant::now();
            let runs = 20;
            for _ in 0..runs {
                std::hint::black_box(docs.search(q, None, None, 20));
            }
            let each = start.elapsed() / runs;
            println!("search {q:?}: {each:?} each");
        }
    }
}
