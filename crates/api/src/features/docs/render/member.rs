// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! A function, method, property or hook: how it is written, and its answer.

use serde_json::Value;

use super::body::member_body;
use super::{list, param_text, params_text, receiver, returns_text, sides_text};
use crate::features::docs::links::ref_url;
use crate::features::docs::model::{Docs, Entry, text_of};

/// How a member is written: `Player.Get(id: integer): Player?`,
/// `player:SetHealth(health: number): boolean, reason?`, `player.Name: string`,
/// `Player.OnDied(function(player: Player, death: PlayerDeath) end): Handler`.
pub fn member_signature(kind: &str, class: &str, class_kind: &str, v: &Value) -> String {
    let name = text_of(v, "name");
    match kind {
        "property" => {
            let owner = if class_kind == "group" {
                class.to_owned()
            } else {
                receiver(class)
            };
            format!("{owner}.{name}: {}", text_of(v, "type"))
        }
        "method" => format!(
            "{}:{name}({}){}",
            receiver(class),
            params_text(v, "params"),
            returns_text(v)
        ),
        "hook" => {
            let mut all: Vec<String> = list(v, "params").into_iter().map(param_text).collect();
            all.push(format!("function({}) end", params_text(v, "args")));
            format!("{class}.{name}({}): Handler", all.join(", "))
        }
        _ => format!(
            "{class}.{name}({}){}",
            params_text(v, "params"),
            returns_text(v)
        ),
    }
}

/// A member's signature from its entry.
pub fn entry_signature(docs: &Docs, e: &Entry) -> Option<String> {
    let class = e.class.as_deref()?;
    let class_kind = docs
        .class(class)
        .map(|c| text_of(&c.value, "kind"))
        .unwrap_or_default();
    Some(member_signature(&e.kind, class, &class_kind, &e.value))
}

/// A function, method, property or hook with its examples.
pub(super) fn member_summary(docs: &Docs, e: &Entry) -> String {
    let class = e.class.as_deref().unwrap_or_default();
    let mut s = format!(
        "# {} ({} of {class})\n\n```lua\n{}\n```\n\n{}\n",
        e.name,
        e.kind,
        entry_signature(docs, e).unwrap_or_default(),
        e.summary
    );
    if e.id.ends_with("@ingame") {
        s.push_str("\nThis is the one inside an in-game function, in the player's game.\n");
    } else if let Some(sides) = sides_text(&e.value) {
        s.push_str(&format!("\n{sides}\n"));
    }
    s.push_str(&member_body(&e.kind, &e.value, "##"));
    s.push_str(&format!(
        "\nThe whole class, with every member: `ref:class/{class}`.\nPage: {}\n",
        ref_url(&e.id)
    ));
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signatures_read_as_lua() {
        let p = json!({ "name": "SetHealth", "params": [{ "name": "health", "type": "number" }],
            "returns": [{ "type": "boolean" }, { "type": "reason?" }] });
        assert_eq!(
            member_signature("method", "Player", "class", &p),
            "player:SetHealth(health: number): boolean, reason?"
        );
        let f = json!({ "name": "Wait", "params": [{ "name": "ms", "type": "integer", "optional": true }] });
        assert_eq!(
            member_signature("function", "Thread", "group", &f),
            "Thread.Wait(ms?: integer)"
        );
        let r = json!({ "name": "Name", "type": "string" });
        assert_eq!(
            member_signature("property", "Resource", "group", &r),
            "Resource.Name: string"
        );
        assert_eq!(
            member_signature("property", "RelationshipGroup", "class", &r),
            "relationshipGroup.Name: string"
        );
        let h = json!({ "name": "OnCallback", "params": [{ "name": "name", "type": "string" }],
            "args": [{ "name": "player", "type": "Player" }, { "name": "data", "type": "any" }] });
        assert_eq!(
            member_signature("hook", "Nui", "group", &h),
            "Nui.OnCallback(name: string, function(player: Player, data: any) end): Handler"
        );
        let v = json!({ "name": "Print", "params": [{ "name": "values", "type": "any", "variadic": true }] });
        assert_eq!(
            member_signature("function", "Log", "group", &v),
            "Log.Print(...: any)"
        );
    }
}
