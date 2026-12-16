// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Any reference entry, readable: what the website's page says, in Markdown.

use serde_json::Value;

use super::body::{example, items};
use super::class::class_summary;
use super::member::member_summary;
use super::{list, sides_text, strings};
use crate::features::docs::links::ref_url;
use crate::features::docs::model::{Docs, Entry, text_of};

/// A reference entry, readable: what the website's page says, in Markdown.
pub fn entry_summary(docs: &Docs, e: &Entry) -> String {
    match e.kind.as_str() {
        "class" => return class_summary(docs, e),
        "function" | "method" | "property" | "hook" if e.class.is_some() => {
            return member_summary(docs, e);
        }
        _ => {}
    }
    let v = &e.value;
    let mut s = format!("# {} ({})\n\n{}\n", e.name, e.kind, e.summary);
    s.push_str(&status(e));
    s.push_str(&facts(v));
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    s.push_str(&items("Parameters", &list(v, "params"), "##"));
    s.push_str(&items("Handler arguments", &list(v, "args"), "##"));
    s.push_str(&items("Fields", &list(v, "fields"), "##"));
    s.push_str(&items("Options", &list(v, "options"), "##"));
    s.push_str(&items("Returns", &list(v, "returns"), "##"));
    for x in list(v, "examples") {
        s.push_str(&example(x, "##"));
    }
    if let Some(example) = v.get("example").and_then(Value::as_str) {
        s.push_str(&format!("\nExample: `{example}`\n"));
    }
    let see = strings(v, "see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s.push_str(&format!("\nPage: {}\n", ref_url(&e.id)));
    s
}

/// The entry's status, unless it is in use.
fn status(e: &Entry) -> String {
    match e.status.as_deref() {
        None | Some("active" | "read") => String::new(),
        Some(status) => format!(
            "\nStatus: {}.\n",
            match status {
                "refused" => "retired: the server refuses it",
                "ignored" => "ignored",
                "ignored-with-note" => "ignored, with a warning",
                other => other,
            }
        ),
    }
}

/// Where it exists and is used, its usage, type, default and the like, and when it takes effect.
fn facts(v: &Value) -> String {
    let mut s = String::new();
    if let Some(sides) = sides_text(v) {
        s.push_str(&format!("\n{sides}\n"));
    }
    let contexts = strings(v, "contexts");
    if !contexts.is_empty() {
        s.push_str(&format!("\nUsed in: {}.\n", contexts.join(", ")));
    }
    for key in [
        "usage", "takes", "type", "default", "source", "ace", "console", "audience",
    ] {
        if let Some(x) = v.get(key).and_then(Value::as_str)
            && !x.is_empty()
        {
            s.push_str(&format!("{}: `{x}`\n", key[..1].to_uppercase() + &key[1..]));
        }
    }
    let aliases = strings(v, "aliases");
    if !aliases.is_empty() {
        s.push_str(&format!("Also written: {}\n", aliases.join(", ")));
    }
    if let Some(live) = v.get("live").and_then(Value::as_bool) {
        s.push_str(if live {
            "Takes effect at once, while the server runs.\n"
        } else {
            "Takes effect on the next start.\n"
        });
    }
    s
}
