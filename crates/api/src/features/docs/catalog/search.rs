// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Search over a kind: exact, then prefix, then inside, then every word; keys looked up exactly.

use serde_json::Value;

use super::model::{Catalog, CatalogItem, OBJECTS};
use super::objects::ObjectNames;
use crate::features::docs::links::{SITE, encode_name};

/// What narrows a search; empty for the whole kind in its order.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter<'a> {
    pub q: &'a str,
    pub class: Option<&'a str>,
    pub character: Option<&'a str>,
    /// Only entries with a picture.
    pub pictures: bool,
}

/// The entries a search found, best first.
pub enum Found<'a> {
    Items(&'a str, Vec<&'a CatalogItem>),
    Objects(&'a ObjectNames, Vec<usize>),
}

/// `0x` and 8 or 16 hex digits, lower case: a key to look up exactly.
fn exact_key(q: &str) -> Option<&str> {
    let hex = q.strip_prefix("0x")?;
    ((hex.len() == 8 || hex.len() == 16) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(hex)
}

impl Catalog {
    /// Every entry of `kind` the filter lets through, best first; `None` for no such kind.
    pub fn find<'a>(&'a self, kind: &str, filter: &Filter<'_>) -> Option<Found<'a>> {
        let q = filter.q.trim().to_lowercase();
        if kind == OBJECTS && !self.objects.is_empty() {
            return Some(Found::Objects(&self.objects, self.find_objects(&q, filter)));
        }
        let kind = self.kind(kind)?;
        let words: Vec<&str> = q.split_whitespace().collect();
        let key = exact_key(&q);
        let mut scored: Vec<(u16, &CatalogItem)> = kind
            .items
            .iter()
            .filter(|item| {
                filter
                    .class
                    .is_none_or(|c| item.class.as_deref() == Some(c))
                    && filter
                        .character
                        .is_none_or(|c| item.character.as_deref() == Some(c))
                    && (!filter.pictures || item.image)
            })
            .filter_map(|item| {
                if q.is_empty() {
                    return Some((0, item));
                }
                let score = if key.is_some() {
                    if item.hashes.contains(&q) { 1000 } else { 0 }
                } else if item.name_lower == q || item.display_lower == q {
                    1000
                } else if item.name_lower.starts_with(&q) || item.display_lower.starts_with(&q) {
                    600
                } else if item.text.contains(&q) {
                    400
                } else if words.len() > 1 && words.iter().all(|w| item.text.contains(w)) {
                    100
                } else {
                    0
                };
                (score > 0).then_some((score, item))
            })
            .collect();
        if !q.is_empty() {
            // Stable: equal scores and names keep the kind's order.
            scored.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.1.sort_name().cmp(b.1.sort_name()))
            });
        }
        Some(Found::Items(
            kind.name.as_str(),
            scored.into_iter().map(|(_, i)| i).collect(),
        ))
    }

    fn find_objects(&self, q: &str, filter: &Filter<'_>) -> Vec<usize> {
        let o = &self.objects;
        // Objects have no class, character or picture.
        if filter.class.is_some() || filter.character.is_some() || filter.pictures {
            return Vec::new();
        }
        if q.is_empty() {
            return (0..o.len()).collect();
        }
        if let Some(hex) = exact_key(q) {
            let mut out: Vec<usize> = if hex.len() == 16 {
                let Ok(key) = u64::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = o.by_key.partition_point(|(k, _)| *k < key);
                o.by_key[at..]
                    .iter()
                    .take_while(|(k, _)| *k == key)
                    .map(|(_, i)| *i as usize)
                    .collect()
            } else {
                let Ok(hash) = u32::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = o.by_joaat.partition_point(|(h, _)| *h < hash);
                o.by_joaat[at..]
                    .iter()
                    .take_while(|(h, _)| *h == hash)
                    .map(|(_, i)| *i as usize)
                    .collect()
            };
            out.sort_unstable();
            return out;
        }
        let words: Vec<&str> = q.split_whitespace().collect();
        let (mut exact, mut prefix, mut inside, mut all) = (vec![], vec![], vec![], vec![]);
        for i in 0..o.len() {
            let name = o.lower(i);
            if name == q {
                exact.push(i);
            } else if name.starts_with(q) {
                prefix.push(i);
            } else if name.contains(q) {
                inside.push(i);
            } else if words.len() > 1 && words.iter().all(|w| name.contains(w)) {
                all.push(i);
            }
        }
        exact.extend(prefix);
        exact.extend(inside);
        exact.extend(all);
        exact
    }
}

impl Found<'_> {
    pub fn len(&self) -> usize {
        match self {
            Found::Items(_, list) => list.len(),
            Found::Objects(_, list) => list.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows from `start`, at most `count`: what the website's lists show.
    pub fn rows(&self, start: usize, count: usize) -> Vec<Value> {
        match self {
            Found::Items(_, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| i.row.clone())
                .collect(),
            Found::Objects(o, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| o.row(*i))
                .collect(),
        }
    }

    /// The entries from `start` in full, with their page's address and the picture's full
    /// address: what the MCP tool answers.
    pub fn entries(&self, start: usize, count: usize) -> Vec<Value> {
        match self {
            Found::Items(kind, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|item| {
                    let mut v = item.value.clone();
                    if let Some(o) = v.as_object_mut() {
                        o.insert(
                            "url".to_owned(),
                            Value::String(format!(
                                "{SITE}/catalog/{kind}/{}",
                                encode_name(&item.slug())
                            )),
                        );
                        if let Some(Value::String(image)) = o.get("image").cloned() {
                            o.insert("image".to_owned(), Value::String(format!("{SITE}{image}")));
                        }
                    }
                    v
                })
                .collect(),
            Found::Objects(o, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| o.entry(*i))
                .collect(),
        }
    }
}
