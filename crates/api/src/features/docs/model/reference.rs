// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The reference (`romevi-api.json`, schema version 2): classes and groups with their members,
//! and the entries of the other kinds, by id and by name.

use std::collections::HashMap;

use serde_json::{Value, json};

use super::{Docs, text_of};

/// A reference entry other than a native: a class, one of its members, or an entry of another
/// kind (shape, event, command, setting...).
pub struct Entry {
    pub id: String,
    pub kind: String,
    /// What follows `ref:<kind>/`: `Player`, `Player.Get`, `Player:SetHealth`, `Nui.Send@ingame`.
    pub name: String,
    /// The class a function, method, property or hook belongs to.
    pub class: Option<String>,
    pub summary: String,
    pub status: Option<String>,
    pub(in crate::features::docs) text: String,
    pub value: Value,
}

/// The kinds of the reference, in the order `list_reference` names them.
pub const KINDS: [&str; 16] = [
    "class",
    "function",
    "method",
    "property",
    "hook",
    "shape",
    "reason",
    "global",
    "page",
    "event",
    "command",
    "setting",
    "convar",
    "manifest",
    "ace",
    "principal",
];

/// A class's lists of members, in the order a class's answer gives them.
const MEMBER_KEYS: [&str; 4] = ["properties", "functions", "methods", "hooks"];

/// Keys of the reference that name a file of the server's repository: never shown.
const PRIVATE_KEYS: [&str; 2] = ["defined_in", "docs_page"];

/// The value without the keys of `PRIVATE_KEYS`, at any depth.
fn public(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| !PRIVATE_KEYS.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), public(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(public).collect()),
        other => other.clone(),
    }
}

/// The other kinds' lists, after the classes.
const OTHER_KEYS: [&str; 11] = [
    "shapes",
    "reasons",
    "globals",
    "page",
    "events",
    "commands",
    "settings",
    "convars",
    "manifest",
    "aces",
    "principals",
];

/// The reference file, its repository paths dropped; an empty object when missing or unreadable.
pub fn parse(text: Option<&str>) -> Value {
    text.and_then(|raw| serde_json::from_str(raw).ok())
        .map(|raw| public(&raw))
        .unwrap_or_else(|| json!({}))
}

fn entry(value: &Value, class: Option<&str>) -> Entry {
    let id = text_of(value, "id");
    let (kind, name) = id
        .strip_prefix("ref:")
        .and_then(|raw| raw.split_once('/'))
        .unwrap_or_default();
    Entry {
        kind: kind.to_owned(),
        name: name.to_owned(),
        class: class.map(str::to_owned),
        summary: text_of(value, "summary"),
        status: value
            .get("status")
            .and_then(Value::as_str)
            .map(str::to_owned),
        text: super::guides::plain(&text_of(value, "description")),
        value: value.clone(),
        id: id.clone(),
    }
}

fn array<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

/// Every entry other than a native, each class followed by its members, and the index by id.
pub fn read(reference: &Value) -> (Vec<Entry>, HashMap<String, usize>) {
    let mut entries = Vec::new();
    for class in array(reference, "classes") {
        entries.push(entry(class, None));
        let name = text_of(class, "name");
        for key in MEMBER_KEYS {
            entries.extend(array(class, key).map(|member| entry(member, Some(&name))));
        }
    }
    for key in OTHER_KEYS {
        entries.extend(array(reference, key).map(|value| entry(value, None)));
    }
    let by_id = entries
        .iter()
        .enumerate()
        .map(|(i, entry)| (entry.id.clone(), i))
        .collect();
    (entries, by_id)
}

impl Docs {
    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    /// The entries a bare name means: `Player`, `Player.Get`, `player:SetHealth` (a dot or a
    /// colon either way), `sv_maxclients`; else the members of that short name (`SetHealth`).
    pub fn named(&self, name: &str) -> Vec<&Entry> {
        let want = name.trim().replace(':', ".").to_lowercase();
        if want.is_empty() {
            return Vec::new();
        }
        let exact: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| entry.name.replace(':', ".").to_lowercase() == want)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        self.entries
            .iter()
            .filter(|entry| {
                entry.class.is_some()
                    && entry
                        .value
                        .get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|name| name.eq_ignore_ascii_case(&want))
            })
            .collect()
    }

    /// A class by name.
    pub fn class(&self, name: &str) -> Option<&Entry> {
        self.entry(&format!("ref:class/{name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repository_paths_are_dropped() {
        let value = json!({ "id": "ref:class/X", "defined_in": "crates/x.api.toml",
            "methods": [{ "id": "ref:method/X:Y", "defined_in": "crates/x.api.toml" }],
            "docs_page": "docs/natives/X.md" });
        assert_eq!(
            public(&value),
            json!({ "id": "ref:class/X", "methods": [{ "id": "ref:method/X:Y" }] })
        );
    }
}
