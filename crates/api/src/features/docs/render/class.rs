// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A class or a group with every member, and what it builds on.

use serde_json::Value;

use super::body::{example, member_body};
use super::member::member_signature;
use super::{list, params_text, receiver, returns_text, sides_text, strings};
use crate::features::docs::links::ref_url;
use crate::features::docs::model::{Docs, Entry, text_of};

/// The classes a class builds on, nearest first: `Pickup` → `Object`, `Entity`.
fn ancestors<'a>(docs: &'a Docs, class: &Value) -> Vec<&'a Entry> {
    let mut result = Vec::new();
    let mut next = class
        .get("extends")
        .and_then(Value::as_str)
        .map(str::to_owned);
    while let Some(name) = next {
        let Some(parent) = docs.class(&name) else {
            break;
        };
        if result
            .iter()
            .any(|entry: &&Entry| entry.name == parent.name)
        {
            break;
        }
        next = parent
            .value
            .get("extends")
            .and_then(Value::as_str)
            .map(str::to_owned);
        result.push(parent);
    }
    result
}

const OPERATORS: [(&str, &str); 13] = [
    ("add", "+"),
    ("sub", "-"),
    ("mul", "*"),
    ("div", "/"),
    ("mod", "%"),
    ("pow", "^"),
    ("idiv", "//"),
    ("unm", "-"),
    ("eq", "=="),
    ("lt", "<"),
    ("le", "<="),
    ("len", "#"),
    ("concat", ".."),
];

/// A class or a group with every member: signatures, descriptions and examples.
pub(super) fn class_summary(docs: &Docs, entry: &Entry) -> String {
    let value = &entry.value;
    let name = &entry.name;
    let kind = text_of(value, "kind");
    let parents = ancestors(docs, value);
    let mut markdown = intro(entry, &kind, &parents);
    markdown.push_str(&call(name, value));
    markdown.push_str(&operators(name, value));
    markdown.push_str(&members(name, &kind, value));
    for parent in &parents {
        markdown.push_str(&inherited(name, parent));
    }
    for example_entry in list(value, "examples") {
        markdown.push_str(&example(example_entry, "##"));
    }
    let see = strings(value, "see");
    if !see.is_empty() {
        markdown.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    markdown.push_str(&format!("\nPage: {}\n", ref_url(&entry.id)));
    markdown
}

/// The heading, what kind of thing it is and how it is called, what it builds on, and its
/// description.
fn intro(entry: &Entry, kind: &str, parents: &[&Entry]) -> String {
    let value = &entry.value;
    let name = &entry.name;
    let object = receiver(name);
    let mut markdown = format!(
        "# {name} ({})\n\n{}\n\n",
        match kind {
            "group" => "group",
            "value" => "value type",
            _ => "class",
        },
        entry.summary
    );
    markdown.push_str(&match kind {
        "group" => format!(
            "A group: functions with no object, called with a dot (`{name}.Function(...)`)."
        ),
        "value" => format!(
            "A value type: made by calling it (`{name}(...)`), its methods called with a colon on a value (`{object}:Method(...)`)."
        ),
        _ => format!(
            "A class: its functions are called with a dot (`{name}.Function(...)`), its methods with a colon on an object (`{object}:Method(...)`), its properties read without a call (`{object}.Property`) and never change."
        ),
    });
    if value.get("global").and_then(Value::as_bool) == Some(false) {
        markdown.push_str(&format!(
            " There is no global `{name}`: a script never makes one itself, it gets one from the API."
        ));
    }
    if let Some(sides) = sides_text(value) {
        markdown.push(' ');
        markdown.push_str(&sides);
    }
    markdown.push('\n');
    if let Some(parent) = parents.first() {
        markdown.push_str(&format!(
            "\nIt builds on `{}`: a {name} has every property and method of {}, listed at the end.\n",
            parent.name,
            parents
                .iter()
                .map(|parent| format!("`{}`", parent.name))
                .collect::<Vec<_>>()
                .join(" and ")
        ));
    }
    let description = text_of(value, "description");
    if !description.is_empty() {
        markdown.push_str(&format!("\n{}\n", description.trim_end()));
    }
    markdown
}

/// A value type's call (`Vector3(x, y, z)`), if it has one.
fn call(name: &str, value: &Value) -> String {
    let Some(call) = value.get("call").filter(|call| call.is_object()) else {
        return String::new();
    };
    let mut markdown = format!(
        "\n## Calling it\n\n```lua\n{name}({}){}\n```\n\n{}\n",
        params_text(call, "params"),
        returns_text(call),
        text_of(call, "summary")
    );
    markdown.push_str(&member_body("function", call, "###"));
    markdown
}

/// The operators a value type takes.
fn operators(name: &str, value: &Value) -> String {
    let operators = list(value, "operators");
    if operators.is_empty() {
        return String::new();
    }
    let mut markdown = "\n## Operators\n\n".to_owned();
    for operator in operators {
        let operator_name = text_of(operator, "op");
        let symbol = OPERATORS
            .iter()
            .find(|(key, _)| *key == operator_name)
            .map_or(operator_name.as_str(), |(_, sym)| sym);
        let with = text_of(operator, "with");
        let returns = text_of(operator, "returns");
        if operator_name == "unm" || operator_name == "len" || with.is_empty() {
            markdown.push_str(&format!("- `{symbol}{name}` gives {returns}\n"));
        } else {
            markdown.push_str(&format!("- `{name} {symbol} {with}` gives {returns}\n"));
        }
    }
    markdown
}

/// Every property, function, method and hook, each with its signature, body and examples.
fn members(name: &str, kind: &str, value: &Value) -> String {
    let mut markdown = String::new();
    for (key, title, kind_of) in [
        ("properties", "Properties", "property"),
        ("functions", "Functions", "function"),
        ("methods", "Methods", "method"),
        ("hooks", "Hooks", "hook"),
    ] {
        let members = list(value, key);
        if members.is_empty() {
            continue;
        }
        markdown.push_str(&format!("\n## {title}\n"));
        for member in members {
            let id = text_of(member, "id");
            markdown.push_str(&format!(
                "\n### {}\n\n`{id}`{}\n\n```lua\n{}\n```\n\n{}\n",
                id.split_once('/').map_or(id.as_str(), |(_, name)| name),
                if id.ends_with("@ingame") {
                    ", inside an in-game function"
                } else {
                    ""
                },
                member_signature(kind_of, name, kind, member),
                text_of(member, "summary")
            ));
            markdown.push_str(&member_body(kind_of, member, "####"));
        }
    }
    markdown
}

/// What the class gets from one class it builds on: its properties and methods, one line each.
fn inherited(name: &str, parent: &Entry) -> String {
    let parent_value = &parent.value;
    let parent_kind = text_of(parent_value, "kind");
    let mut lines = String::new();
    for (key, kind_of) in [("properties", "property"), ("methods", "method")] {
        for member in list(parent_value, key) {
            lines.push_str(&format!(
                "- `{}`: {} (`{}`)\n",
                member_signature(kind_of, name, &parent_kind, member),
                text_of(member, "summary"),
                text_of(member, "id")
            ));
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n## From {}\n\nOn a {name} as on any {}; each one's id gives its details and example.\n\n{lines}",
        parent.name, parent.name
    )
}
