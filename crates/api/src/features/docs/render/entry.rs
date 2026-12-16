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
pub fn entry_summary(docs: &Docs, entry: &Entry) -> String {
    match entry.kind.as_str() {
        "class" => return class_summary(docs, entry),
        "function" | "method" | "property" | "hook" if entry.class.is_some() => {
            return member_summary(docs, entry);
        }
        _ => {}
    }
    let value = &entry.value;
    let mut markdown = format!("# {} ({})\n\n{}\n", entry.name, entry.kind, entry.summary);
    markdown.push_str(&status(entry));
    markdown.push_str(&facts(value));
    let description = text_of(value, "description");
    if !description.is_empty() {
        markdown.push_str(&format!("\n{}\n", description.trim_end()));
    }
    markdown.push_str(&items("Parameters", &list(value, "params"), "##"));
    markdown.push_str(&items("Handler arguments", &list(value, "args"), "##"));
    markdown.push_str(&items("Fields", &list(value, "fields"), "##"));
    markdown.push_str(&items("Options", &list(value, "options"), "##"));
    markdown.push_str(&items("Returns", &list(value, "returns"), "##"));
    for example_entry in list(value, "examples") {
        markdown.push_str(&example(example_entry, "##"));
    }
    if let Some(example) = value.get("example").and_then(Value::as_str) {
        markdown.push_str(&format!("\nExample: `{example}`\n"));
    }
    let see = strings(value, "see");
    if !see.is_empty() {
        markdown.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    markdown.push_str(&format!("\nPage: {}\n", ref_url(&entry.id)));
    markdown
}

/// The entry's status, unless it is in use.
fn status(entry: &Entry) -> String {
    match entry.status.as_deref() {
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
fn facts(value: &Value) -> String {
    let mut markdown = String::new();
    if let Some(sides) = sides_text(value) {
        markdown.push_str(&format!("\n{sides}\n"));
    }
    let contexts = strings(value, "contexts");
    if !contexts.is_empty() {
        markdown.push_str(&format!("\nUsed in: {}.\n", contexts.join(", ")));
    }
    for key in [
        "usage", "takes", "type", "default", "source", "ace", "console", "audience",
    ] {
        if let Some(text) = value.get(key).and_then(Value::as_str)
            && !text.is_empty()
        {
            markdown.push_str(&format!(
                "{}: `{text}`\n",
                key[..1].to_uppercase() + &key[1..]
            ));
        }
    }
    let aliases = strings(value, "aliases");
    if !aliases.is_empty() {
        markdown.push_str(&format!("Also written: {}\n", aliases.join(", ")));
    }
    if let Some(live) = value.get("live").and_then(Value::as_bool) {
        markdown.push_str(if live {
            "Takes effect at once, while the server runs.\n"
        } else {
            "Takes effect on the next start.\n"
        });
    }
    markdown
}
