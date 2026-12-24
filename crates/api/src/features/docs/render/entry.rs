// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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
        markdown.push_str(&written_example(example));
    }
    let see = strings(value, "see");
    if !see.is_empty() {
        markdown.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    markdown.push_str(&format!("\nPage: {}\n", ref_url(&entry.id)));
    markdown
}

/// An example: in the text when it is one line, else a block of its own (a table and a key of a
/// server's TOML file).
fn written_example(example: &str) -> String {
    if example.contains('\n') {
        format!("\nExample:\n\n```\n{example}\n```\n")
    } else {
        format!("\nExample: `{example}`\n")
    }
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

/// The facts shown as `Label: value`, by their keys in the reference.
const LABELLED: [(&str, &str); 8] = [
    ("usage", "Usage"),
    ("takes", "Takes"),
    ("type", "Type"),
    ("default", "Default"),
    ("source", "Source"),
    ("ace", "Ace"),
    ("console_example", "Console"),
    ("audience", "Audience"),
];

/// `text` as code, unless it has code of its own in it.
fn as_code(text: &str) -> String {
    if text.contains('`') {
        text.to_owned()
    } else {
        format!("`{text}`")
    }
}

/// Where a setting is written: its key and table in server.toml, or in secrets.toml.
fn place(value: &Value) -> Option<String> {
    let table = value.get("table").and_then(Value::as_str)?;
    let key = value.get("key").and_then(Value::as_str)?;
    let secret = value.get("secret").and_then(Value::as_bool) == Some(true);
    let file = if secret {
        "secrets.toml"
    } else {
        "server.toml"
    };
    Some(match table {
        "" => format!("In {file}: `{key}`, above the first table."),
        table => format!("In {file}: `{key}` under `[{table}]`."),
    })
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
    if let Some(place) = place(value) {
        markdown.push_str(&format!("\n{place}\n"));
    }
    for (key, label) in LABELLED {
        if let Some(text) = value.get(key).and_then(Value::as_str)
            && !text.is_empty()
        {
            markdown.push_str(&format!("{label}: {}\n", as_code(text)));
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_setting_says_its_file_its_key_and_its_console_line() {
        let setting = json!({
            "table": "visibility", "key": "rays", "secret": false, "live": true,
            "takes": "a whole number", "default": "600",
            "console_example": "set visibility_rays 800",
        });
        let said = facts(&setting);
        for line in [
            "In server.toml: `rays` under `[visibility]`.",
            "Takes: `a whole number`",
            "Default: `600`",
            "Console: `set visibility_rays 800`",
            "Takes effect at once",
        ] {
            assert!(said.contains(line), "{line}\n{said}");
        }
        let key = json!({ "table": "server", "key": "license_key", "secret": true });
        assert!(facts(&key).contains("In secrets.toml: `license_key` under `[server]`."));
        let words = json!({ "table": "", "key": "include", "takes": "`\"a\"` or `\"b\"`" });
        assert!(facts(&words).contains("above the first table"));
        assert!(facts(&words).contains("Takes: `\"a\"` or `\"b\"`\n"));
    }

    #[test]
    fn an_example_of_several_lines_is_a_block() {
        assert_eq!(written_example("a = 1"), "\nExample: `a = 1`\n");
        assert_eq!(
            written_example("[a]\nb = 1"),
            "\nExample:\n\n```\n[a]\nb = 1\n```\n"
        );
    }
}
