// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The reference, readable: what the website's pages say about a native, a class, a member or
//! another entry, in Markdown, for the MCP server's answers.

mod body;
mod class;
mod entry;
mod member;
mod native;

use serde_json::Value;

pub use entry::entry_summary;
pub use member::{entry_signature, member_signature};
pub use native::{native_calls, native_calls_json, native_summary, signature};

use super::model::text_of;

fn list<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect()
}

fn strings(value: &Value, key: &str) -> Vec<String> {
    list(value, key)
        .into_iter()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

fn flag(value: &Value, key: &str) -> bool {
    value.get(key).and_then(Value::as_bool) == Some(true)
}

/// `Exists in server scripts and in in-game functions.`
fn sides_text(value: &Value) -> Option<String> {
    let sides: Vec<&str> = strings(value, "sides")
        .iter()
        .map(|side| match side.as_str() {
            "server" => "server scripts",
            "ingame" => "in-game functions",
            _ => "elsewhere",
        })
        .collect();
    (!sides.is_empty()).then(|| format!("Exists in {}.", sides.join(" and in ")))
}

/// The name a method's object goes by in a signature: `player` for `Player`.
pub fn receiver(class: &str) -> String {
    let mut chars = class.chars();
    chars
        .next()
        .map(|first| first.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `name?: type`, `...: any`.
fn param_text(param: &Value) -> String {
    let type_name = text_of(param, "type");
    let name = if flag(param, "variadic") {
        "...".to_owned()
    } else {
        format!(
            "{}{}",
            text_of(param, "name"),
            if flag(param, "optional") { "?" } else { "" }
        )
    };
    if type_name.is_empty() {
        name
    } else {
        format!("{name}: {type_name}")
    }
}

fn params_text(value: &Value, key: &str) -> String {
    list(value, key)
        .into_iter()
        .map(param_text)
        .collect::<Vec<_>>()
        .join(", ")
}

/// `: boolean, reason?`, or nothing.
fn returns_text(value: &Value) -> String {
    let types: Vec<String> = list(value, "returns")
        .into_iter()
        .map(|returned| text_of(returned, "type"))
        .collect();
    if types.is_empty() {
        String::new()
    } else {
        format!(": {}", types.join(", "))
    }
}
