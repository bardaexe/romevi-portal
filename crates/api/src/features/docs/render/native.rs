// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! A native, readable: its signature, the three ways to call it, and its examples.

use serde_json::{Value, json};

use super::body::example;
use super::list;
use crate::features::docs::links::SITE;
use crate::features::docs::model::{Docs, Native, text_of};

/// `int GET_ENTITY_HEALTH(Entity entity)`.
pub fn signature(n: &Native) -> String {
    let params: Vec<String> = n
        .value
        .get("params")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| format!("{} {}", text_of(p, "type"), text_of(p, "name")))
        .collect();
    format!(
        "{} {}({})",
        text_of(&n.value, "returns"),
        n.name,
        params.join(", ")
    )
}

/// What stands in for a parameter the native writes into (`Native.Out('vector3')`), or None
/// for one it reads.
fn out_argument(ty: &str) -> Option<&'static str> {
    let base = ty.strip_suffix('*')?;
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
pub fn native_calls(n: &Native) -> [String; 3] {
    let mut args = Vec::new();
    let mut outs = Vec::new();
    for p in list(&n.value, "params") {
        let name = text_of(p, "name");
        match out_argument(&text_of(p, "type")) {
            Some(out) => {
                args.push(out.to_owned());
                outs.push(name);
            }
            None => args.push(name),
        }
    }
    let call = format!("{}.{}({})", n.domain, n.name, args.join(", "));
    let mut results = Vec::new();
    if text_of(&n.value, "returns") != "void" {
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
pub fn native_calls_json(n: &Native) -> Value {
    if n.refused.is_some() {
        return Value::Null;
    }
    let [ingame, server, server_await] = native_calls(n);
    json!({ "ingame": ingame, "server": server, "server_await": server_await })
}

/// A native, readable: its domain, signature, the three ways to call it, and its examples.
pub fn native_summary(docs: &Docs, n: &Native) -> String {
    let mut s = format!(
        "# {}\n\nA native of the domain `{}` (the game's namespace {}), hash {}. How sure its name is: {}{}.\n",
        n.name,
        n.domain,
        n.namespace,
        n.hash,
        n.confidence,
        if n.documented {
            "; fully documented"
        } else {
            "; its signature only"
        },
    );
    s.push_str(why_not(n));
    s.push_str(&format!("\n```c\n{}\n```\n", signature(n)));
    if n.refused.is_none() {
        s.push_str(&calling(n));
    }
    if !n.aliases.is_empty() {
        s.push_str(&format!(
            "\nOlder names, which search finds but a script cannot call: {}.\n",
            n.aliases.join(", ")
        ));
    }
    for e in list(&n.value, "examples") {
        s.push_str(&example(e, "##"));
    }
    s.push_str(&format!(
        "\nThese are GTA VI's natives (game build {}): a GTA V native of the same name may take other \
arguments. Where a class has a method for the same thing (`player:SetHealth`, `vehicle:SetLocked`), \
use the method: the server keeps that state and every game agrees.\nPage: {SITE}/natives/{}\n",
        docs.game_build, n.name
    ));
    s
}

/// Why it cannot be called, or why its name starts with `_`; nothing otherwise.
fn why_not(n: &Native) -> &'static str {
    match n.refused.as_deref() {
        Some("crash") => "\nIt cannot be called: it crashes the game, so ROME VI never runs it.\n",
        Some(_) => {
            "\nIt cannot be called: it has no name yet, and a native is called by its name only.\n"
        }
        None if n.name.starts_with('_') => {
            "\nIts name starts with `_`: ROME VI proposes it while the game's real name is not proven. \
The underscore is part of the name. When the real name is proven, that becomes the name to call.\n"
        }
        None => "",
    }
}

/// The three ways to call it, and what its entity and written-into parameters take.
fn calling(n: &Native) -> String {
    let [ingame, server, server_await] = native_calls(n);
    let mut s = format!(
        "\n## Calling it\n\n```lua\n-- In an in-game function: runs in that game, now\n{ingame}\n\
-- On the server: sent to that player's game; returns nothing, and works anywhere\n{server}\n\
-- On the server, in a thread: sent, and waits for the game's answer (up to 10 seconds)\n{server_await}\n```\n"
    );
    let params = list(&n.value, "params");
    let types: Vec<String> = params.iter().map(|p| text_of(p, "type")).collect();
    if types
        .iter()
        .any(|t| ["Entity", "Ped", "Vehicle", "Object", "Pickup"].contains(&t.as_str()))
    {
        s.push_str(
            "\nWhere it takes an entity, give the game's handle or an API object: a `Vehicle`, `Ped`, \
`Object` or `Pickup` arrives as that game's entity, and a `Player` as that player's ped there.\n",
        );
    }
    if types.iter().any(|t| out_argument(t).is_some()) {
        s.push_str(
            "\n`Native.Out(kind)` stands in for each parameter the native writes into; what it wrote \
comes back after the native's own result, in the order of the parameters.\n",
        );
    }
    s
}
