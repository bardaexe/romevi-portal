// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The objects: hundreds of thousands of names, with their keys.

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::features::docs::hashes::{joaat, model_key};

/// The objects' names, with their keys sorted for exact lookups. The names are held as one
/// text with each name's place in it, and the same text in lower case (ASCII lower case keeps
/// every byte where it is), rather than a string each: there are hundreds of thousands.
#[derive(Default)]
pub struct ObjectNames {
    pub(super) text: String,
    pub(super) lower: String,
    pub(super) spans: Vec<(u32, u32)>,
    /// The few whose keys are not their names' hashes: model key, JOAAT.
    pub(super) odd: HashMap<String, (String, Option<String>)>,
    pub(super) by_key: Vec<(u64, u32)>,
    pub(super) by_joaat: Vec<(u32, u32)>,
}

impl ObjectNames {
    pub(super) fn new(source: &str, odd: HashMap<String, (String, Option<String>)>) -> Self {
        let mut text = String::with_capacity(source.len());
        let mut spans = Vec::new();
        for name in source.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let start = u32::try_from(text.len()).unwrap_or(u32::MAX);
            text.push_str(name);
            let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
            spans.push((start, end));
        }
        let lower = text.to_ascii_lowercase();
        let mut out = Self {
            text,
            lower,
            spans,
            odd,
            ..Self::default()
        };
        for i in 0..out.len() {
            let (key, hash) = out.keys(out.name(i));
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            out.by_key.push((key, i));
            out.by_joaat.push((hash, i));
        }
        out.by_key.sort_unstable();
        out.by_joaat.sort_unstable();
        out
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// The `i`th name, as `objects.txt` spells it.
    pub fn name(&self, i: usize) -> &str {
        let (start, end) = self.spans[i];
        &self.text[start as usize..end as usize]
    }

    /// The `i`th name in lower case.
    pub(super) fn lower(&self, i: usize) -> &str {
        let (start, end) = self.spans[i];
        &self.lower[start as usize..end as usize]
    }

    /// Every name, in the file's order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        (0..self.len()).map(|i| self.name(i))
    }

    pub(super) fn keys(&self, name: &str) -> (u64, u32) {
        let parse = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
        match self.odd.get(name) {
            Some((key, hash)) => (
                parse(key).unwrap_or_else(|| model_key(name)),
                hash.as_deref()
                    .and_then(parse)
                    .and_then(|h| u32::try_from(h).ok())
                    .unwrap_or_else(|| joaat(name)),
            ),
            None => (model_key(name), joaat(name)),
        }
    }

    /// `{name, hash, joaat}`: the MCP tool's form.
    pub(super) fn entry(&self, i: usize) -> Value {
        let name = self.name(i);
        let (key, hash) = self.keys(name);
        json!({ "name": name, "hash": format!("0x{key:016X}"), "joaat": format!("0x{hash:08X}") })
    }

    /// The list's form: the name, or `{name, hash, joaat}` for one whose keys are not its
    /// name's hashes (the website's page files do the same).
    pub(super) fn row(&self, i: usize) -> Value {
        if self.odd.contains_key(self.name(i)) {
            self.entry(i)
        } else {
            Value::String(self.name(i).to_owned())
        }
    }
}
