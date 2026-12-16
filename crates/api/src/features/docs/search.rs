// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Search, ranked like the website's (romevi-docs' `src/docs/search.ts`): the whole query as a
//! title, then as its start, then inside it, then every word somewhere, title words counting
//! most.

use serde::Serialize;

use super::links::{SITE, native_name, ref_url};
use super::model::{Docs, Native};
use super::render::signature;

/// Added to a whole guide's score, so it ranks above its sections.
const GUIDE_BONUS: f64 = 40.0;
/// Added to a guide section's score.
const SECTION_BONUS: f64 = 12.0;
/// Added to a reference entry's score.
const ENTRY_BONUS: f64 = 25.0;
/// Added to a native's score.
const NATIVE_BONUS: f64 = 8.0;
/// Score: the title or name is the query.
const SCORE_EXACT: f64 = 1000.0;
/// Score: the title starts with the query (less a point per character of title).
const SCORE_TITLE_PREFIX: f64 = 700.0;
/// Score: the title holds the query (less a point per character of title).
const SCORE_TITLE_CONTAINS: f64 = 500.0;
/// The most title characters taken off a score.
const TITLE_LENGTH_COUNTED: usize = 200;
/// Score for each query word in the title.
const SCORE_WORD_IN_TITLE: f64 = 60.0;
/// Score for each query word in the detail line.
const SCORE_WORD_IN_DETAIL: f64 = 20.0;
/// Score for each query word in the text.
const SCORE_WORD_IN_TEXT: f64 = 8.0;
/// Score: a native's hash starts with the query's hex.
const SCORE_HASH_PREFIX: f64 = 300.0;
/// Score: a native's name starts with the query (less a point per character of name).
const SCORE_NAME_PREFIX: f64 = 650.0;
/// Score: a native's names hold the query (less a point per character of name).
const SCORE_NAME_CONTAINS: f64 = 450.0;
/// Score for each query word in a native's names.
const SCORE_NAME_WORD: f64 = 40.0;
/// Name characters per point taken off a word match.
const NAME_CHARACTERS_PER_POINT: f64 = 10.0;
/// Added for a documented native.
const DOCUMENTED_BONUS: f64 = 6.0;
/// Taken off for a native scripts may not call.
const REFUSED_PENALTY: f64 = 20.0;
/// Characters of text shown when no query word is found in it.
const FALLBACK_CHARACTERS: usize = 200;
/// Characters shown before the first query word.
const CHARACTERS_BEFORE: usize = 60;
/// Characters in a snippet.
const SNIPPET_CHARACTERS: usize = 220;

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
        let needle = query.trim().to_lowercase();
        if needle.is_empty() {
            return Vec::new();
        }
        let wants = |asked: &str| {
            kind.is_none_or(|want| want == asked || (want == "guide" && asked == "section"))
        };
        let mut hits = Vec::new();
        if wants("guide") {
            hits.extend(self.guide_hits(&needle, audience));
        }
        if audience.is_none_or(|wanted| wanted == "developers" || wanted == "owners") {
            hits.extend(self.entry_hits(&needle, &wants));
            if wants("native") {
                hits.extend(self.native_hits(query, &needle, limit));
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.title.cmp(&b.title)));
        hits.truncate(limit);
        hits
    }

    /// The guides' parts that match: a guide by its title, a section by its heading.
    fn guide_hits(&self, query: &str, audience: Option<&str>) -> Vec<Hit> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut hits = Vec::new();
        for part in &self.parts {
            let guide = &self.guides[part.guide];
            if let Some(wanted) = audience
                && guide.audience != wanted
                && guide.audience != "all"
            {
                continue;
            }
            let (title, detail, kind) = if part.heading.is_empty() {
                (&guide.title, &guide.description, "guide")
            } else {
                (&part.heading, &guide.title, "section")
            };
            let score = score_text(query, &words, title, detail, &part.text);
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
                kind: kind.to_owned(),
                title: if kind == "section" {
                    format!("{} › {}", guide.title, part.heading)
                } else {
                    guide.title.clone()
                },
                url,
                snippet: snippet(&part.text, &words, detail),
                score: score
                    + if kind == "guide" {
                        GUIDE_BONUS
                    } else {
                        SECTION_BONUS
                    },
            });
        }
        hits
    }

    /// The reference entries of the kinds wanted that match. `Player:SetHealth` and
    /// `Player.SetHealth` find the same entry.
    fn entry_hits(&self, query: &str, wants: &dyn Fn(&str) -> bool) -> Vec<Hit> {
        let dotted = query.replace(':', ".");
        let dotted_words: Vec<&str> = dotted.split_whitespace().collect();
        self.entries
            .iter()
            .filter(|entry| wants(&entry.kind))
            .filter_map(|entry| {
                let title = entry.name.replace(':', ".");
                let score = score_text(&dotted, &dotted_words, &title, &entry.summary, &entry.text);
                (score > 0.0).then(|| Hit {
                    id: entry.id.clone(),
                    kind: entry.kind.clone(),
                    title: entry.name.clone(),
                    url: ref_url(&entry.id),
                    snippet: entry.summary.replace('`', ""),
                    score: score + ENTRY_BONUS,
                })
            })
            .collect()
    }

    /// The natives that match, as hits.
    fn native_hits(&self, query: &str, lower: &str, limit: usize) -> Vec<Hit> {
        let words: Vec<&str> = lower.split_whitespace().collect();
        self.search_natives(query, None, false, limit)
            .into_iter()
            .map(|(i, _)| {
                let native = &self.natives[i];
                Hit {
                    id: format!("ref:native/{}", native.name),
                    kind: "native".to_owned(),
                    title: native.name.clone(),
                    url: format!("{SITE}/natives/{}", native.name),
                    snippet: format!(
                        "Native.{} · {} · {}",
                        native.domain,
                        native.hash,
                        signature(native)
                    ),
                    score: native_score(native, lower, &words) + NATIVE_BONUS,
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
        let query = native_name(query).to_lowercase();
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut result: Vec<(usize, f64)> = self
            .natives
            .iter()
            .enumerate()
            .filter(|(_, native)| {
                namespace.is_none_or(|namespace| {
                    let namespace = namespace.trim();
                    let namespace = namespace.strip_prefix("Native.").unwrap_or(namespace);
                    native.namespace.eq_ignore_ascii_case(namespace)
                }) && (!documented_only || native.documented)
            })
            .filter_map(|(i, native)| {
                let score = if query.is_empty() {
                    1.0
                } else {
                    native_score(native, &query, &words)
                };
                (score > 0.0).then_some((i, score))
            })
            .collect();
        result.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(self.natives[a.0].name.cmp(&self.natives[b.0].name))
        });
        result.truncate(limit);
        result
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

fn score_text(query: &str, words: &[&str], title: &str, detail: &str, text: &str) -> f64 {
    let title_lower = title.to_lowercase();
    if title_lower == query {
        return SCORE_EXACT;
    }
    if title_lower.starts_with(query) {
        return SCORE_TITLE_PREFIX - title_lower.len().min(TITLE_LENGTH_COUNTED) as f64;
    }
    if title_lower.contains(query) {
        return SCORE_TITLE_CONTAINS - title_lower.len().min(TITLE_LENGTH_COUNTED) as f64;
    }
    let detail_lower = detail.to_lowercase();
    let text_lower = text.to_lowercase();
    let mut score = 0.0;
    for word in words {
        if title_lower.contains(word) {
            score += SCORE_WORD_IN_TITLE;
        } else if detail_lower.contains(word) {
            score += SCORE_WORD_IN_DETAIL;
        } else if text_lower.contains(word) {
            score += SCORE_WORD_IN_TEXT;
        } else {
            return 0.0;
        }
    }
    score
}

fn native_score(native: &Native, query: &str, words: &[&str]) -> f64 {
    let name = native.name.to_lowercase();
    if let Some(hex) = query.strip_prefix("0x")
        && !hex.is_empty()
        && hex.chars().all(|character| character.is_ascii_hexdigit())
    {
        let hash = native.hash.to_lowercase();
        return if hash == format!("0x{hex:0>16}") {
            SCORE_EXACT
        } else if hash[2..].starts_with(hex) {
            SCORE_HASH_PREFIX
        } else {
            0.0
        };
    }
    // One spelling: the game's name (or an older one), whole or by its words.
    let mut score = if name == query {
        SCORE_EXACT
    } else if name.starts_with(query) {
        SCORE_NAME_PREFIX - name.len() as f64
    } else if native.key.contains(query) {
        SCORE_NAME_CONTAINS - name.len() as f64
    } else if words.iter().all(|word| native.key.contains(word)) {
        SCORE_NAME_WORD * words.len() as f64 - name.len() as f64 / NAME_CHARACTERS_PER_POINT
    } else {
        0.0
    };
    if score > 0.0 {
        if native.documented {
            score += DOCUMENTED_BONUS;
        }
        if native.refused.is_some() {
            score -= REFUSED_PENALTY;
        }
    }
    score
}

fn snippet(text: &str, words: &[&str], fallback: &str) -> String {
    let lower = text.to_lowercase();
    let Some(at) = words.iter().filter_map(|word| lower.find(word)).min() else {
        return if fallback.is_empty() {
            text.chars().take(FALLBACK_CHARACTERS).collect()
        } else {
            fallback.to_owned()
        };
    };
    let start = text[..at]
        .char_indices()
        .rev()
        .nth(CHARACTERS_BEFORE)
        .map_or(0, |(i, _)| i);
    let snippet: String = text[start..].chars().take(SNIPPET_CHARACTERS).collect();
    format!("{}{snippet}…", if start > 0 { "…" } else { "" })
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
            hits.iter().any(|hit| hit.id == "page:owners/install"),
            "{hits:?}"
        );
        let hits = docs.search("entity health", None, Some("native"), 10);
        assert!(
            hits.iter().any(|hit| hit.title == "GET_ENTITY_HEALTH"),
            "{hits:?}"
        );
        assert!(hits.iter().all(|hit| hit.snippet.starts_with("Native.")));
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
        for query in queries {
            let start = Instant::now();
            let runs = 20;
            for _ in 0..runs {
                std::hint::black_box(docs.search(query, None, None, 20));
            }
            let each = start.elapsed() / runs;
            println!("search {query:?}: {each:?} each");
        }
    }
}
