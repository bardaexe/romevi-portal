// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a member says beyond its signature: its notes, parameters, results and examples.

use serde_json::Value;

use super::{flag, list, strings};
use crate::features::docs::model::text_of;

pub(super) fn example(example: &Value, level: &str) -> String {
    let mut markdown = format!(
        "\n{level} Example: {}\n\n```lua\n{}\n```\n",
        text_of(example, "title"),
        text_of(example, "lua").trim_end()
    );
    let page = text_of(example, "page");
    if !page.is_empty() {
        markdown.push_str(&format!(
            "\nIn the page:\n\n```js\n{}\n```\n",
            page.trim_end()
        ));
    }
    markdown
}

/// A list of parameters, arguments, fields or results under a heading.
pub(super) fn items(title: &str, values: &[&Value], level: &str) -> String {
    if values.is_empty() {
        return String::new();
    }
    let mut markdown = format!("\n{level} {title}\n\n");
    for param in values {
        let name = text_of(param, "name");
        let type_name = param
            .get("type")
            .or_else(|| param.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let doc = text_of(param, "doc");
        let mut line = if name.is_empty() {
            format!("- `{type_name}`")
        } else if type_name.is_empty() {
            format!("- `{name}`")
        } else {
            format!("- `{name}` ({type_name})")
        };
        if flag(param, "optional") {
            line.push_str(", optional");
        }
        if flag(param, "variadic") {
            line.push_str(", any number");
        }
        if !doc.is_empty() {
            line.push_str(": ");
            line.push_str(&doc);
        }
        markdown.push_str(&line);
        markdown.push('\n');
    }
    markdown
}

/// What a function, method, property or hook says beyond its signature and summary.
pub(super) fn member_body(kind: &str, value: &Value, level: &str) -> String {
    let mut markdown = String::new();
    if flag(value, "waits") {
        markdown.push_str(
            "\nIt waits: call it in a thread (a hook's handler, a command, a timer, `Thread.Create`).\n",
        );
    }
    if kind == "hook" {
        markdown.push_str(if flag(value, "asks") {
            "\nIt asks: a handler that returns `false` refuses, and one refusal is enough. The answer is what the handler returns before it first waits.\n"
        } else {
            "\nEach handler runs as its own thread, so it may wait. `handler:Remove()` takes it off.\n"
        });
    }
    let reasons = strings(value, "reasons");
    if !reasons.is_empty() {
        markdown.push_str(&format!(
            "\nWith `false`, the reason is one of: {}.\n",
            reasons
                .iter()
                .map(|returned| format!("`{returned}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let description = text_of(value, "description");
    if !description.is_empty() {
        markdown.push_str(&format!("\n{}\n", description.trim_end()));
    }
    markdown.push_str(&items("Parameters", &list(value, "params"), level));
    markdown.push_str(&items("Handler arguments", &list(value, "args"), level));
    let returns: Vec<&Value> = list(value, "returns")
        .into_iter()
        .filter(|returned| !text_of(returned, "doc").is_empty())
        .collect();
    markdown.push_str(&items("Returns", &returns, level));
    for example_entry in list(value, "examples") {
        markdown.push_str(&example(example_entry, level));
    }
    let see = strings(value, "see");
    if !see.is_empty() {
        markdown.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    markdown
}
