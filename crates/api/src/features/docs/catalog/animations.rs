// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The animations: the game's clip dictionaries, each with its clips' names, as the docs site's
//! `animations.txt` holds them (one dictionary a line: its name, a tab, its clips separated by
//! spaces, a tab and its marks; empty fields at the end left out).

use serde_json::{Map, Value, json};

use super::model::ANIMATIONS;
use crate::features::docs::hashes::joaat;
use crate::features::docs::links::{SITE, encode_name};

/// A line's mark: the game's own scripts name the dictionary.
const IN_SCRIPTS: char = '*';
/// A line's mark: the dictionary has more clips than its line lists.
const MORE_CLIPS: char = '+';

/// Where a dictionary's name and clips are in the text, and its marks.
struct Dictionary {
    name: (u32, u32),
    clips: (u32, u32),
    scripts: bool,
    more: bool,
}

/// The clip dictionaries. The file is held as one text, lower case (the game's names are; ASCII
/// lower case keeps every byte where it is), with each dictionary's place in it: there are tens
/// of thousands, with hundreds of thousands of clips.
#[derive(Default)]
pub struct ClipDictionaries {
    text: String,
    dictionaries: Vec<Dictionary>,
    /// The JOAAT of each dictionary's name and of each of its clips' names, with the
    /// dictionary, sorted for exact lookups.
    by_hash: Vec<(u32, u32)>,
}

/// A byte offset as the spans keep it.
fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

impl ClipDictionaries {
    pub(super) fn new(source: &str) -> Self {
        let text = source.to_ascii_lowercase();
        let mut dictionaries = Vec::new();
        let mut start = 0;
        for line in text.split('\n') {
            let line_start = start;
            start += line.len() + 1;
            let line = line.trim_end_matches('\r');
            if line.trim().is_empty() {
                continue;
            }
            let mut fields = line.splitn(3, '\t');
            let name = fields.next().unwrap_or_default();
            let clips = fields.next().unwrap_or_default();
            let marks = fields.next().unwrap_or_default();
            let clips_start = line_start + name.len() + 1;
            dictionaries.push(Dictionary {
                name: (offset(line_start), offset(line_start + name.len())),
                clips: (offset(clips_start), offset(clips_start + clips.len())),
                scripts: marks.contains(IN_SCRIPTS),
                more: marks.contains(MORE_CLIPS),
            });
        }
        let mut result = Self {
            text,
            dictionaries,
            by_hash: Vec::new(),
        };
        for i in 0..result.len() {
            let at = offset(i);
            result.by_hash.push((joaat(result.name(i)), at));
            let hashes: Vec<u32> = result.clips(i).map(joaat).collect();
            result
                .by_hash
                .extend(hashes.into_iter().map(|hash| (hash, at)));
        }
        result.by_hash.sort_unstable();
        result.by_hash.dedup();
        result
    }

    pub fn is_empty(&self) -> bool {
        self.dictionaries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.dictionaries.len()
    }

    fn span(&self, (start, end): (u32, u32)) -> &str {
        self.text
            .get(start as usize..end as usize)
            .unwrap_or_default()
    }

    /// The `i`th dictionary's name.
    pub fn name(&self, i: usize) -> &str {
        self.span(self.dictionaries[i].name)
    }

    /// The `i`th dictionary's clips, space separated.
    fn clip_text(&self, i: usize) -> &str {
        self.span(self.dictionaries[i].clips)
    }

    /// The `i`th dictionary's clips' names.
    pub fn clips(&self, i: usize) -> impl Iterator<Item = &str> {
        self.clip_text(i).split(' ').filter(|clip| !clip.is_empty())
    }

    /// The dictionaries whose name or one of whose clips' names hashes to `hash`, in order.
    pub(super) fn by_hash(&self, hash: u32) -> Vec<usize> {
        let at = self.by_hash.partition_point(|(entry, _)| *entry < hash);
        let mut result: Vec<usize> = self.by_hash[at..]
            .iter()
            .take_while(|(entry, _)| *entry == hash)
            .map(|(_, i)| *i as usize)
            .collect();
        result.sort_unstable();
        result
    }

    /// Every dictionary that holds the (lower case) query, best first: its name is the query,
    /// starts with it or holds it, then a clip's name holds it, then its name and clips hold
    /// every word of it.
    pub(super) fn matching(&self, query: &str) -> Vec<usize> {
        let words: Vec<&str> = query.split_whitespace().collect();
        let (mut exact, mut prefix, mut inside, mut clip, mut all) =
            (vec![], vec![], vec![], vec![], vec![]);
        for i in 0..self.len() {
            let name = self.name(i);
            let clips = self.clip_text(i);
            if name == query {
                exact.push(i);
            } else if name.starts_with(query) {
                prefix.push(i);
            } else if name.contains(query) {
                inside.push(i);
            } else if clips.contains(query) {
                clip.push(i);
            } else if words.len() > 1
                && words
                    .iter()
                    .all(|word| name.contains(word) || clips.contains(word))
            {
                all.push(i);
            }
        }
        for rest in [prefix, inside, clip, all] {
            exact.extend(rest);
        }
        exact
    }

    /// The list's form, as the website's page files have it: `{name, clips, scripts?, more?}`.
    pub(super) fn row(&self, i: usize) -> Value {
        let dictionary = &self.dictionaries[i];
        let mut row = Map::new();
        row.insert("name".to_owned(), Value::from(self.name(i)));
        row.insert(
            "clips".to_owned(),
            Value::from(self.clips(i).collect::<Vec<_>>()),
        );
        if dictionary.scripts {
            row.insert("scripts".to_owned(), Value::Bool(true));
        }
        if dictionary.more {
            row.insert("more".to_owned(), Value::Bool(true));
        }
        Value::Object(row)
    }

    /// The MCP tool's form: the name, its JOAAT, its clips, the marks and the list's address.
    pub(super) fn entry(&self, i: usize) -> Value {
        let dictionary = &self.dictionaries[i];
        let name = self.name(i);
        json!({
            "name": name,
            "joaat": format!("0x{:08X}", joaat(name)),
            "clips": self.clips(i).collect::<Vec<_>>(),
            "in_scripts": dictionary.scripts,
            "more_clips": dictionary.more,
            "url": format!("{SITE}/catalog/{ANIMATIONS}?q={}", encode_name(name)),
        })
    }
}
