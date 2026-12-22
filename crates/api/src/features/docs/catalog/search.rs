// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Search over a kind: exact, then prefix, then inside, then every word; keys looked up exactly.

use serde_json::Value;

use super::animations::ClipDictionaries;
use super::model::{ANIMATIONS, Catalog, CatalogItem, OBJECTS};
use super::objects::ObjectNames;
use crate::features::docs::links::{SITE, encode_name};

/// Hex digits in a 32-bit hash.
const HASH_DIGITS: usize = 8;
/// Hex digits in a 64-bit key.
const KEY_DIGITS: usize = 16;
/// Score: the name, or a hash, is the query.
const SCORE_EXACT: u16 = 1000;
/// Score: the name starts with the query.
const SCORE_PREFIX: u16 = 600;
/// Score: the item's text holds the query.
const SCORE_CONTAINS: u16 = 400;
/// Score: the item's text holds every word of the query.
const SCORE_ALL_WORDS: u16 = 100;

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
    Dictionaries(&'a ClipDictionaries, Vec<usize>),
}

/// `0x` and 8 or 16 hex digits, lower case: a key to look up exactly.
fn exact_key(query: &str) -> Option<&str> {
    let hex = query.strip_prefix("0x")?;
    ((hex.len() == HASH_DIGITS || hex.len() == KEY_DIGITS)
        && hex.bytes().all(|byte| byte.is_ascii_hexdigit()))
    .then_some(hex)
}

/// How well `item` matches the query: 0 for not at all. `by_key`: the query is a hash or key,
/// matched only exactly.
fn score(item: &CatalogItem, query: &str, words: &[&str], by_key: bool) -> u16 {
    if by_key {
        if item.hashes.iter().any(|hash| hash == query) {
            SCORE_EXACT
        } else {
            0
        }
    } else if item.name_lower == query || item.display_lower == query {
        SCORE_EXACT
    } else if item.name_lower.starts_with(query) || item.display_lower.starts_with(query) {
        SCORE_PREFIX
    } else if item.text.contains(query) {
        SCORE_CONTAINS
    } else if words.len() > 1 && words.iter().all(|word| item.text.contains(word)) {
        SCORE_ALL_WORDS
    } else {
        0
    }
}

impl Catalog {
    /// Every entry of `kind` the filter lets through, best first; `None` for no such kind.
    pub fn find<'a>(&'a self, kind: &str, filter: &Filter<'_>) -> Option<Found<'a>> {
        let query = filter.q.trim().to_lowercase();
        if kind == OBJECTS && !self.objects.is_empty() {
            return Some(Found::Objects(
                &self.objects,
                self.find_objects(&query, filter),
            ));
        }
        if kind == ANIMATIONS && !self.animations.is_empty() {
            return Some(Found::Dictionaries(
                &self.animations,
                self.find_dictionaries(&query, filter),
            ));
        }
        let kind = self.kind(kind)?;
        let words: Vec<&str> = query.split_whitespace().collect();
        let key = exact_key(&query);
        let mut scored: Vec<(u16, &CatalogItem)> = kind
            .items
            .iter()
            .filter(|item| {
                filter
                    .class
                    .is_none_or(|class| item.class.as_deref() == Some(class))
                    && filter
                        .character
                        .is_none_or(|character| item.character.as_deref() == Some(character))
                    && (!filter.pictures || item.image)
            })
            .filter_map(|item| {
                if query.is_empty() {
                    return Some((0, item));
                }
                let score = score(item, &query, &words, key.is_some());
                (score > 0).then_some((score, item))
            })
            .collect();
        if !query.is_empty() {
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

    /// The clip dictionaries: by part of a dictionary's or a clip's name, or exactly by the JOAAT
    /// of either (they have no 64-bit key).
    fn find_dictionaries(&self, query: &str, filter: &Filter<'_>) -> Vec<usize> {
        let dictionaries = &self.animations;
        if filter.class.is_some() || filter.character.is_some() || filter.pictures {
            return Vec::new();
        }
        if query.is_empty() {
            return (0..dictionaries.len()).collect();
        }
        match exact_key(query) {
            Some(hex) if hex.len() == HASH_DIGITS => u32::from_str_radix(hex, 16)
                .map(|hash| dictionaries.by_hash(hash))
                .unwrap_or_default(),
            Some(_) => Vec::new(),
            None => dictionaries.matching(query),
        }
    }

    fn find_objects(&self, query: &str, filter: &Filter<'_>) -> Vec<usize> {
        let objects = &self.objects;
        // Objects have no class, character or picture.
        if filter.class.is_some() || filter.character.is_some() || filter.pictures {
            return Vec::new();
        }
        if query.is_empty() {
            return (0..objects.len()).collect();
        }
        if let Some(hex) = exact_key(query) {
            let mut result: Vec<usize> = if hex.len() == KEY_DIGITS {
                let Ok(key) = u64::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = objects
                    .by_key
                    .partition_point(|(entry_key, _)| *entry_key < key);
                objects.by_key[at..]
                    .iter()
                    .take_while(|(entry_key, _)| *entry_key == key)
                    .map(|(_, i)| *i as usize)
                    .collect()
            } else {
                let Ok(hash) = u32::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = objects.by_joaat.partition_point(|(joaat, _)| *joaat < hash);
                objects.by_joaat[at..]
                    .iter()
                    .take_while(|(joaat, _)| *joaat == hash)
                    .map(|(_, i)| *i as usize)
                    .collect()
            };
            result.sort_unstable();
            return result;
        }
        let words: Vec<&str> = query.split_whitespace().collect();
        let (mut exact, mut prefix, mut inside, mut all) = (vec![], vec![], vec![], vec![]);
        for i in 0..objects.len() {
            let name = objects.lower(i);
            if name == query {
                exact.push(i);
            } else if name.starts_with(query) {
                prefix.push(i);
            } else if name.contains(query) {
                inside.push(i);
            } else if words.len() > 1 && words.iter().all(|word| name.contains(word)) {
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
            Found::Dictionaries(_, list) => list.len(),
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
            Found::Objects(objects, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| objects.row(*i))
                .collect(),
            Found::Dictionaries(dictionaries, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| dictionaries.row(*i))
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
                    let mut value = item.value.clone();
                    if let Some(object) = value.as_object_mut() {
                        object.insert(
                            "url".to_owned(),
                            Value::String(format!(
                                "{SITE}/catalog/{kind}/{}",
                                encode_name(&item.slug())
                            )),
                        );
                        // A path is on the docs site; a render has its storage's full address.
                        if let Some(Value::String(image)) = object.get("image").cloned()
                            && image.starts_with('/')
                        {
                            object.insert(
                                "image".to_owned(),
                                Value::String(format!("{SITE}{image}")),
                            );
                        }
                    }
                    value
                })
                .collect(),
            Found::Objects(objects, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| objects.entry(*i))
                .collect(),
            Found::Dictionaries(dictionaries, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| dictionaries.entry(*i))
                .collect(),
        }
    }
}
