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

fn list<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    v.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect()
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    list(v, key)
        .into_iter()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

/// `Exists in server scripts and in in-game functions.`
fn sides_text(v: &Value) -> Option<String> {
    let sides: Vec<&str> = strings(v, "sides")
        .iter()
        .map(|s| match s.as_str() {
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
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `name?: type`, `...: any`.
fn param_text(p: &Value) -> String {
    let ty = text_of(p, "type");
    let name = if flag(p, "variadic") {
        "...".to_owned()
    } else {
        format!(
            "{}{}",
            text_of(p, "name"),
            if flag(p, "optional") { "?" } else { "" }
        )
    };
    if ty.is_empty() {
        name
    } else {
        format!("{name}: {ty}")
    }
}

fn params_text(v: &Value, key: &str) -> String {
    list(v, key)
        .into_iter()
        .map(param_text)
        .collect::<Vec<_>>()
        .join(", ")
}

/// `: boolean, reason?`, or nothing.
fn returns_text(v: &Value) -> String {
    let types: Vec<String> = list(v, "returns")
        .into_iter()
        .map(|r| text_of(r, "type"))
        .collect();
    if types.is_empty() {
        String::new()
    } else {
        format!(": {}", types.join(", "))
    }
}
