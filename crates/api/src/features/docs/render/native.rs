// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A native, readable: its signature, the three ways to call it, and its examples.

use serde_json::{Value, json};

use super::body::example;
use super::list;
use crate::features::docs::links::SITE;
use crate::features::docs::model::{Docs, Native, text_of};

/// `int GET_ENTITY_HEALTH(Entity entity)`.
pub fn signature(native: &Native) -> String {
    let params: Vec<String> = native
        .value
        .get("params")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|param| format!("{} {}", text_of(param, "type"), text_of(param, "name")))
        .collect();
    format!(
        "{} {}({})",
        text_of(&native.value, "returns"),
        native.name,
        params.join(", ")
    )
}

/// What stands in for a parameter the native writes into (`Native.Out('vector3')`), or None
/// for one it reads.
fn out_argument(type_name: &str) -> Option<&'static str> {
    let base = type_name.strip_suffix('*')?;
    Some(match base.trim() {
        "const char" | "char" => return None,
        "float" => "Native.Out('float')",
        "BOOL" => "Native.Out('bool')",
        "Vector3" => "Native.Out('vector3')",
        "Entity" | "Ped" | "Vehicle" | "Object" | "Pickup" => "Native.Out('entity')",
        _ => "Native.Out()",
    })
}

/// The three ways to call a native: in an in-game function; from the server, sent; and from the
/// server, waiting for the result.
pub fn native_calls(native: &Native) -> [String; 3] {
    let mut args = Vec::new();
    let mut outs = Vec::new();
    for param in list(&native.value, "params") {
        let name = text_of(param, "name");
        match out_argument(&text_of(param, "type")) {
            Some(result) => {
                args.push(result.to_owned());
                outs.push(name);
            }
            None => args.push(name),
        }
    }
    let call = format!("{}.{}({})", native.domain, native.name, args.join(", "));
    let mut results = Vec::new();
    if text_of(&native.value, "returns") != "void" {
        results.push("result".to_owned());
    }
    results.extend(outs);
    let assign = if results.is_empty() {
        String::new()
    } else {
        format!("local {} = ", results.join(", "))
    };
    [
        format!("{assign}Native.{call}"),
        format!("player.Native.{call}"),
        format!("{assign}player.Native.Await.{call}"),
    ]
}

/// The call forms as JSON, for the tools' results: null for a native that cannot be called.
pub fn native_calls_json(native: &Native) -> Value {
    if native.refused.is_some() {
        return Value::Null;
    }
    let [ingame, server, server_await] = native_calls(native);
    json!({ "ingame": ingame, "server": server, "server_await": server_await })
}

/// A native, readable: its domain, signature, the three ways to call it, and its examples.
pub fn native_summary(docs: &Docs, native: &Native) -> String {
    let mut markdown = format!(
        "# {}\n\nA native of the domain `{}` (the game's namespace {}), hash {}. How sure its name is: {}{}.\n",
        native.name,
        native.domain,
        native.namespace,
        native.hash,
        native.confidence,
        if native.documented {
            "; fully documented"
        } else {
            "; its signature only"
        },
    );
    markdown.push_str(why_not(native));
    markdown.push_str(&format!("\n```c\n{}\n```\n", signature(native)));
    if native.refused.is_none() {
        markdown.push_str(&calling(native));
    }
    if !native.aliases.is_empty() {
        markdown.push_str(&format!(
            "\nOlder names, which search finds but a script cannot call: {}.\n",
            native.aliases.join(", ")
        ));
    }
    for example_entry in list(&native.value, "examples") {
        markdown.push_str(&example(example_entry, "##"));
    }
    markdown.push_str(&format!(
        "\nThese are GTA VI's natives (game build {}): a GTA V native of the same name may take other \
arguments. Where a class has a method for the same thing (`player:SetHealth`, `vehicle:SetLocked`), \
use the method: the server keeps that state and every game agrees.\nPage: {SITE}/natives/{}\n",
        docs.game_build, native.name
    ));
    markdown
}

/// Why it cannot be called, or why its name starts with `_`; nothing otherwise.
fn why_not(native: &Native) -> &'static str {
    match native.refused.as_deref() {
        Some("crash") => "\nIt cannot be called: it crashes the game, so ROME VI never runs it.\n",
        Some(_) => {
            "\nIt cannot be called: it has no name yet, and a native is called by its name only.\n"
        }
        None if native.name.starts_with('_') => {
            "\nIts name starts with `_`: ROME VI proposes it while the game's real name is not proven. \
The underscore is part of the name. When the real name is proven, that becomes the name to call.\n"
        }
        None => "",
    }
}

/// The three ways to call it, and what its entity and written-into parameters take.
fn calling(native: &Native) -> String {
    let [ingame, server, server_await] = native_calls(native);
    let mut markdown = format!(
        "\n## Calling it\n\n```lua\n-- In an in-game function: runs in that game, now\n{ingame}\n\
-- On the server: sent to that player's game; returns nothing, and works anywhere\n{server}\n\
-- On the server, in a thread: sent, and waits for the game's answer (up to 10 seconds)\n{server_await}\n```\n"
    );
    let params = list(&native.value, "params");
    let types: Vec<String> = params.iter().map(|param| text_of(param, "type")).collect();
    if types.iter().any(|type_name| {
        ["Entity", "Ped", "Vehicle", "Object", "Pickup"].contains(&type_name.as_str())
    }) {
        markdown.push_str(
            "\nWhere it takes an entity, give the game's handle or an API object: a `Vehicle`, `Ped`, \
`Object` or `Pickup` arrives as that game's entity, and a `Player` as that player's ped there.\n",
        );
    }
    if types
        .iter()
        .any(|type_name| out_argument(type_name).is_some())
    {
        markdown.push_str(
            "\n`Native.Out(kind)` stands in for each parameter the native writes into; what it wrote \
comes back after the native's own result, in the order of the parameters.\n",
        );
    }
    markdown
}
