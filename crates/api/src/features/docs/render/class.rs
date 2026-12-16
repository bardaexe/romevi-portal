// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! A class or a group with every member, and what it builds on.

use serde_json::Value;

use super::body::{example, member_body};
use super::member::member_signature;
use super::{list, params_text, receiver, returns_text, sides_text, strings};
use crate::features::docs::links::ref_url;
use crate::features::docs::model::{Docs, Entry, text_of};

/// The classes a class builds on, nearest first: `Pickup` → `Object`, `Entity`.
fn ancestors<'a>(docs: &'a Docs, class: &Value) -> Vec<&'a Entry> {
    let mut out = Vec::new();
    let mut next = class
        .get("extends")
        .and_then(Value::as_str)
        .map(str::to_owned);
    while let Some(name) = next {
        let Some(parent) = docs.class(&name) else {
            break;
        };
        if out.iter().any(|e: &&Entry| e.name == parent.name) {
            break;
        }
        next = parent
            .value
            .get("extends")
            .and_then(Value::as_str)
            .map(str::to_owned);
        out.push(parent);
    }
    out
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
pub(super) fn class_summary(docs: &Docs, e: &Entry) -> String {
    let v = &e.value;
    let name = &e.name;
    let kind = text_of(v, "kind");
    let parents = ancestors(docs, v);
    let mut s = intro(e, &kind, &parents);
    s.push_str(&call(name, v));
    s.push_str(&operators(name, v));
    s.push_str(&members(name, &kind, v));
    for parent in &parents {
        s.push_str(&inherited(name, parent));
    }
    for x in list(v, "examples") {
        s.push_str(&example(x, "##"));
    }
    let see = strings(v, "see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s.push_str(&format!("\nPage: {}\n", ref_url(&e.id)));
    s
}

/// The heading, what kind of thing it is and how it is called, what it builds on, and its
/// description.
fn intro(e: &Entry, kind: &str, parents: &[&Entry]) -> String {
    let v = &e.value;
    let name = &e.name;
    let object = receiver(name);
    let mut s = format!(
        "# {name} ({})\n\n{}\n\n",
        match kind {
            "group" => "group",
            "value" => "value type",
            _ => "class",
        },
        e.summary
    );
    s.push_str(&match kind {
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
    if v.get("global").and_then(Value::as_bool) == Some(false) {
        s.push_str(&format!(
            " There is no global `{name}`: a script never makes one itself, it gets one from the API."
        ));
    }
    if let Some(sides) = sides_text(v) {
        s.push(' ');
        s.push_str(&sides);
    }
    s.push('\n');
    if let Some(parent) = parents.first() {
        s.push_str(&format!(
            "\nIt builds on `{}`: a {name} has every property and method of {}, listed at the end.\n",
            parent.name,
            parents
                .iter()
                .map(|p| format!("`{}`", p.name))
                .collect::<Vec<_>>()
                .join(" and ")
        ));
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    s
}

/// A value type's call (`Vector3(x, y, z)`), if it has one.
fn call(name: &str, v: &Value) -> String {
    let Some(call) = v.get("call").filter(|c| c.is_object()) else {
        return String::new();
    };
    let mut s = format!(
        "\n## Calling it\n\n```lua\n{name}({}){}\n```\n\n{}\n",
        params_text(call, "params"),
        returns_text(call),
        text_of(call, "summary")
    );
    s.push_str(&member_body("function", call, "###"));
    s
}

/// The operators a value type takes.
fn operators(name: &str, v: &Value) -> String {
    let operators = list(v, "operators");
    if operators.is_empty() {
        return String::new();
    }
    let mut s = "\n## Operators\n\n".to_owned();
    for op in operators {
        let o = text_of(op, "op");
        let symbol = OPERATORS
            .iter()
            .find(|(k, _)| *k == o)
            .map_or(o.as_str(), |(_, sym)| sym);
        let with = text_of(op, "with");
        let returns = text_of(op, "returns");
        if o == "unm" || o == "len" || with.is_empty() {
            s.push_str(&format!("- `{symbol}{name}` gives {returns}\n"));
        } else {
            s.push_str(&format!("- `{name} {symbol} {with}` gives {returns}\n"));
        }
    }
    s
}

/// Every property, function, method and hook, each with its signature, body and examples.
fn members(name: &str, kind: &str, v: &Value) -> String {
    let mut s = String::new();
    for (key, title, kind_of) in [
        ("properties", "Properties", "property"),
        ("functions", "Functions", "function"),
        ("methods", "Methods", "method"),
        ("hooks", "Hooks", "hook"),
    ] {
        let members = list(v, key);
        if members.is_empty() {
            continue;
        }
        s.push_str(&format!("\n## {title}\n"));
        for m in members {
            let id = text_of(m, "id");
            s.push_str(&format!(
                "\n### {}\n\n`{id}`{}\n\n```lua\n{}\n```\n\n{}\n",
                id.split_once('/').map_or(id.as_str(), |(_, n)| n),
                if id.ends_with("@ingame") {
                    ", inside an in-game function"
                } else {
                    ""
                },
                member_signature(kind_of, name, kind, m),
                text_of(m, "summary")
            ));
            s.push_str(&member_body(kind_of, m, "####"));
        }
    }
    s
}

/// What the class gets from one class it builds on: its properties and methods, one line each.
fn inherited(name: &str, parent: &Entry) -> String {
    let pv = &parent.value;
    let pk = text_of(pv, "kind");
    let mut lines = String::new();
    for (key, kind_of) in [("properties", "property"), ("methods", "method")] {
        for m in list(pv, key) {
            lines.push_str(&format!(
                "- `{}`: {} (`{}`)\n",
                member_signature(kind_of, name, &pk, m),
                text_of(m, "summary"),
                text_of(m, "id")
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
