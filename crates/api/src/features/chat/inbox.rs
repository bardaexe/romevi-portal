// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Stream's channel answers read field by field into what the launcher shows, as the portal's
//! pages read them (web `features/chat/stream.ts`). A field Stream leaves out reads as empty:
//! nothing here fails on an answer's shape.

use serde_json::Value;
use uuid::Uuid;

use super::model::{Line, Speaker, Summary};

/// What a message from someone no longer known shows as their name.
const SOMEONE: &str = "Someone";

fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

/// A channel's own field, whether Stream sends custom fields flat or under `custom`.
fn field(channel: &Value, name: &str) -> Option<String> {
    text(&channel[name]).or_else(|| text(&channel["custom"][name]))
}

fn speaker(user: &Value) -> Speaker {
    let id = text(&user["id"]).unwrap_or_default();
    let name = text(&user["name"])
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            if id.is_empty() {
                SOMEONE.to_owned()
            } else {
                id.clone()
            }
        });
    let image = text(&user["image"]).filter(|image| !image.is_empty());
    Speaker { id, name, image }
}

/// What people wrote: Stream's own notes (`system`) and deleted messages are left out.
fn written(message: &Value) -> bool {
    message["type"].as_str() != Some("system") && message["deleted_at"].is_null()
}

/// One message as Stream keeps it.
pub fn line(message: &Value) -> Line {
    Line {
        id: text(&message["id"]).unwrap_or_default(),
        text: text(&message["text"]).unwrap_or_default(),
        user: speaker(&message["user"]),
        created_at: text(&message["created_at"]).unwrap_or_default(),
    }
}

/// One channel's messages that people wrote, oldest first.
pub fn lines(entry: &Value) -> Vec<Line> {
    entry["messages"]
        .as_array()
        .map(|messages| messages.iter().filter(|m| written(m)).map(line).collect())
        .unwrap_or_default()
}

/// How many messages in the channel `me` has not read.
pub fn unread(entry: &Value, me: Uuid) -> u64 {
    let me = me.to_string();
    entry["read"]
        .as_array()
        .and_then(|receipts| {
            receipts
                .iter()
                .find(|receipt| receipt["user"]["id"].as_str() == Some(me.as_str()))
        })
        .and_then(|receipt| receipt["unread_messages"].as_u64())
        .unwrap_or(0)
}

/// One channel of a Stream answer as the launcher's list shows it.
pub fn summary(entry: &Value, me: Uuid) -> Summary {
    let channel = &entry["channel"];
    let members = entry["members"]
        .as_array()
        .map(|members| {
            members
                .iter()
                .map(|member| match member.get("user") {
                    Some(user) => speaker(user),
                    None => speaker(&serde_json::json!({ "id": member["user_id"] })),
                })
                .collect()
        })
        .unwrap_or_default();
    let kind = if field(channel, "kind").as_deref() == Some("group") {
        "group"
    } else {
        "direct"
    };
    Summary {
        id: text(&channel["id"]).unwrap_or_default(),
        kind,
        name: field(channel, "name"),
        owner_id: field(channel, "owner"),
        members,
        last: lines(entry).pop(),
        at: text(&channel["last_message_at"])
            .or_else(|| text(&channel["created_at"]))
            .unwrap_or_default(),
        unread: unread(entry, me),
    }
}

/// Every channel of a `query_channels` answer, in Stream's order (the most recent first).
pub fn summaries(answer: &Value, me: Uuid) -> Vec<Summary> {
    answer["channels"]
        .as_array()
        .map(|channels| channels.iter().map(|entry| summary(entry, me)).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ME: &str = "00000000-0000-0000-0000-000000000001";

    fn me() -> Uuid {
        ME.parse().unwrap()
    }

    fn answer() -> Value {
        json!({ "channels": [
            {
                "channel": { "id": "c1", "type": "romevi", "kind": "group", "name": "Crew", "owner": ME, "last_message_at": "2026-12-17T10:00:00Z", "created_at": "2026-12-01T10:00:00Z" },
                "members": [
                    { "user_id": ME, "user": { "id": ME, "name": "Ana", "image": "https://portal/a.png" } },
                    { "user_id": "u2", "user": { "id": "u2", "name": "Ben" } }
                ],
                "messages": [
                    { "id": "m1", "text": "hi", "type": "regular", "user": { "id": "u2", "name": "Ben" }, "created_at": "2026-12-17T09:00:00Z" },
                    { "id": "m2", "text": "Ben joined", "type": "system", "user": { "id": "u2" }, "created_at": "2026-12-17T09:30:00Z" },
                    { "id": "m3", "text": "", "type": "deleted", "deleted_at": "2026-12-17T09:40:00Z", "user": { "id": "u2" } }
                ],
                "read": [
                    { "user": { "id": "u2" }, "unread_messages": 0 },
                    { "user": { "id": ME }, "unread_messages": 3 }
                ]
            },
            { "channel": { "id": "c2", "custom": { "kind": "direct" }, "created_at": "2026-12-02T10:00:00Z" }, "members": [{ "user_id": "u3" }] }
        ] })
    }

    #[test]
    fn channels_read_as_the_launcher_shows_them() {
        let list = summaries(&answer(), me());
        assert_eq!(list.len(), 2);
        let group = &list[0];
        assert_eq!(
            (group.id.as_str(), group.kind, group.name.as_deref()),
            ("c1", "group", Some("Crew"))
        );
        assert_eq!(group.owner_id.as_deref(), Some(ME));
        assert_eq!(group.unread, 3, "the asker's own receipt");
        assert_eq!(group.at, "2026-12-17T10:00:00Z");
        assert_eq!(
            group.members[0],
            Speaker {
                id: ME.into(),
                name: "Ana".into(),
                image: Some("https://portal/a.png".into())
            }
        );
        let last = group.last.as_ref().unwrap();
        assert_eq!(
            (
                last.id.as_str(),
                last.text.as_str(),
                last.user.name.as_str()
            ),
            ("m1", "hi", "Ben"),
            "system notes and deleted messages are not the last message"
        );
        let direct = &list[1];
        assert_eq!(direct.kind, "direct");
        assert_eq!(direct.unread, 0, "no receipt: nothing unread");
        assert!(direct.last.is_none());
        assert_eq!(
            direct.at, "2026-12-02T10:00:00Z",
            "no message: when it began"
        );
        assert_eq!(
            direct.members[0].name, "u3",
            "a member without a name shows its id"
        );
    }

    #[test]
    fn an_empty_or_odd_answer_is_an_empty_list() {
        assert!(summaries(&json!({}), me()).is_empty());
        assert!(summaries(&Value::Null, me()).is_empty());
        assert!(lines(&json!({ "messages": "no" })).is_empty());
        assert_eq!(unread(&json!({ "read": [{ "user": {} }] }), me()), 0);
        assert_eq!(speaker(&json!({})).name, SOMEONE);
    }
}
