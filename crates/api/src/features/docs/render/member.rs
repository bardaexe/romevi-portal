// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A function, method, property or hook: how it is written, and its answer.

use serde_json::Value;

use super::body::member_body;
use super::{list, param_text, params_text, receiver, returns_text, sides_text};
use crate::features::docs::links::ref_url;
use crate::features::docs::model::{Docs, Entry, text_of};

/// How a member is written: `Player.Get(id: integer): Player?`,
/// `player:SetHealth(health: number): boolean, reason?`, `player.Name: string`,
/// `Player.OnDied(function(player: Player, death: PlayerDeath) end): Handler`.
pub fn member_signature(kind: &str, class: &str, class_kind: &str, value: &Value) -> String {
    let name = text_of(value, "name");
    match kind {
        "property" => {
            let owner = if class_kind == "group" {
                class.to_owned()
            } else {
                receiver(class)
            };
            format!("{owner}.{name}: {}", text_of(value, "type"))
        }
        "method" => format!(
            "{}:{name}({}){}",
            receiver(class),
            params_text(value, "params"),
            returns_text(value)
        ),
        "hook" => {
            let mut all: Vec<String> = list(value, "params").into_iter().map(param_text).collect();
            all.push(format!("function({}) end", params_text(value, "args")));
            format!("{class}.{name}({}): Handler", all.join(", "))
        }
        _ => format!(
            "{class}.{name}({}){}",
            params_text(value, "params"),
            returns_text(value)
        ),
    }
}

/// A member's signature from its entry.
pub fn entry_signature(docs: &Docs, entry: &Entry) -> Option<String> {
    let class = entry.class.as_deref()?;
    let class_kind = docs
        .class(class)
        .map(|class| text_of(&class.value, "kind"))
        .unwrap_or_default();
    Some(member_signature(
        &entry.kind,
        class,
        &class_kind,
        &entry.value,
    ))
}

/// A function, method, property or hook with its examples.
pub(super) fn member_summary(docs: &Docs, entry: &Entry) -> String {
    let class = entry.class.as_deref().unwrap_or_default();
    let mut markdown = format!(
        "# {} ({} of {class})\n\n```lua\n{}\n```\n\n{}\n",
        entry.name,
        entry.kind,
        entry_signature(docs, entry).unwrap_or_default(),
        entry.summary
    );
    if entry.id.ends_with("@ingame") {
        markdown.push_str("\nThis is the one inside an in-game function, in the player's game.\n");
    } else if let Some(sides) = sides_text(&entry.value) {
        markdown.push_str(&format!("\n{sides}\n"));
    }
    markdown.push_str(&member_body(&entry.kind, &entry.value, "##"));
    markdown.push_str(&format!(
        "\nThe whole class, with every member: `ref:class/{class}`.\nPage: {}\n",
        ref_url(&entry.id)
    ));
    markdown
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signatures_read_as_lua() {
        let setter = json!({ "name": "SetHealth", "params": [{ "name": "health", "type": "number" }],
            "returns": [{ "type": "boolean" }, { "type": "reason?" }] });
        assert_eq!(
            member_signature("method", "Player", "class", &setter),
            "player:SetHealth(health: number): boolean, reason?"
        );
        let wait = json!({ "name": "Wait", "params": [{ "name": "ms", "type": "integer", "optional": true }] });
        assert_eq!(
            member_signature("function", "Thread", "group", &wait),
            "Thread.Wait(ms?: integer)"
        );
        let returned = json!({ "name": "Name", "type": "string" });
        assert_eq!(
            member_signature("property", "Resource", "group", &returned),
            "Resource.Name: string"
        );
        assert_eq!(
            member_signature("property", "RelationshipGroup", "class", &returned),
            "relationshipGroup.Name: string"
        );
        let hook = json!({ "name": "OnCallback", "params": [{ "name": "name", "type": "string" }],
            "args": [{ "name": "player", "type": "Player" }, { "name": "data", "type": "any" }] });
        assert_eq!(
            member_signature("hook", "Nui", "group", &hook),
            "Nui.OnCallback(name: string, function(player: Player, data: any) end): Handler"
        );
        let value = json!({ "name": "Print", "params": [{ "name": "values", "type": "any", "variadic": true }] });
        assert_eq!(
            member_signature("function", "Log", "group", &value),
            "Log.Print(...: any)"
        );
    }
}
