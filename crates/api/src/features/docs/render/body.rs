// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! What a member says beyond its signature: its notes, parameters, results and examples.

use serde_json::Value;

use super::{flag, list, strings};
use crate::features::docs::model::text_of;

pub(super) fn example(e: &Value, level: &str) -> String {
    let mut s = format!(
        "\n{level} Example: {}\n\n```lua\n{}\n```\n",
        text_of(e, "title"),
        text_of(e, "lua").trim_end()
    );
    let page = text_of(e, "page");
    if !page.is_empty() {
        s.push_str(&format!(
            "\nIn the page:\n\n```js\n{}\n```\n",
            page.trim_end()
        ));
    }
    s
}

/// A list of parameters, arguments, fields or results under a heading.
pub(super) fn items(title: &str, values: &[&Value], level: &str) -> String {
    if values.is_empty() {
        return String::new();
    }
    let mut s = format!("\n{level} {title}\n\n");
    for p in values {
        let name = text_of(p, "name");
        let ty = p
            .get("type")
            .or_else(|| p.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let doc = text_of(p, "doc");
        let mut line = if name.is_empty() {
            format!("- `{ty}`")
        } else if ty.is_empty() {
            format!("- `{name}`")
        } else {
            format!("- `{name}` ({ty})")
        };
        if flag(p, "optional") {
            line.push_str(", optional");
        }
        if flag(p, "variadic") {
            line.push_str(", any number");
        }
        if !doc.is_empty() {
            line.push_str(": ");
            line.push_str(&doc);
        }
        s.push_str(&line);
        s.push('\n');
    }
    s
}

/// What a function, method, property or hook says beyond its signature and summary.
pub(super) fn member_body(kind: &str, v: &Value, level: &str) -> String {
    let mut s = String::new();
    if flag(v, "waits") {
        s.push_str(
            "\nIt waits: call it in a thread (a hook's handler, a command, a timer, `Thread.Create`).\n",
        );
    }
    if kind == "hook" {
        s.push_str(if flag(v, "asks") {
            "\nIt asks: a handler that returns `false` refuses, and one refusal is enough. The answer is what the handler returns before it first waits.\n"
        } else {
            "\nEach handler runs as its own thread, so it may wait. `handler:Remove()` takes it off.\n"
        });
    }
    let reasons = strings(v, "reasons");
    if !reasons.is_empty() {
        s.push_str(&format!(
            "\nWith `false`, the reason is one of: {}.\n",
            reasons
                .iter()
                .map(|r| format!("`{r}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    s.push_str(&items("Parameters", &list(v, "params"), level));
    s.push_str(&items("Handler arguments", &list(v, "args"), level));
    let returns: Vec<&Value> = list(v, "returns")
        .into_iter()
        .filter(|r| !text_of(r, "doc").is_empty())
        .collect();
    s.push_str(&items("Returns", &returns, level));
    for e in list(v, "examples") {
        s.push_str(&example(e, level));
    }
    let see = strings(v, "see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s
}
