// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the conversation endpoints read and answer.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::features::friends::Person;

#[derive(Serialize)]
pub struct Token {
    pub api_key: String,
    pub user_id: Uuid,
    pub token: String,
    /// Unix seconds; ask again before then.
    pub expires: i64,
    pub channel_type: &'static str,
}

/// How someone stands with the asker: friends, a block either way, whether they take messages.
#[derive(sqlx::FromRow)]
pub struct Standing {
    pub nickname: String,
    pub friends: bool,
    pub blocked: bool,
    pub open: bool,
}

#[derive(Serialize)]
pub struct Started {
    pub id: Uuid,
}

#[derive(Deserialize)]
pub struct NewDirect {
    pub user: Uuid,
}

#[derive(Deserialize)]
pub struct NewGroup {
    pub name: String,
    pub members: Vec<Uuid>,
}

#[derive(sqlx::FromRow)]
pub struct Conversation {
    pub id: Uuid,
    pub kind: String,
    pub name: Option<String>,
    pub owner_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct View {
    pub id: Uuid,
    pub kind: String,
    pub name: Option<String>,
    pub owner_id: Option<Uuid>,
    pub members: Vec<Person>,
    /// Direct: whether you can write now; when not, why (`not_friends`, `cannot_message`).
    pub can_send: bool,
    pub reason: Option<String>,
}

#[derive(Deserialize)]
pub struct Rename {
    pub name: String,
}

#[derive(Deserialize)]
pub struct NewMembers {
    pub members: Vec<Uuid>,
}

#[derive(Deserialize)]
pub struct NewMessage {
    pub text: String,
}

/// Someone as a conversation shows them: Stream's copy of their nickname and picture.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
}

/// One message as the launcher shows it.
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Line {
    pub id: String,
    pub text: String,
    pub user: Speaker,
    /// RFC 3339, as Stream wrote it.
    pub created_at: String,
}

/// One conversation in the launcher's list: who is in it, what was said last, how much of it
/// the asker has not read (Stream's read state, the same the portal's pages show).
#[derive(Serialize, Debug)]
pub struct Summary {
    pub id: String,
    /// `direct` or `group`.
    pub kind: &'static str,
    pub name: Option<String>,
    pub owner_id: Option<String>,
    pub members: Vec<Speaker>,
    pub last: Option<Line>,
    /// When it last moved: its last message, or when it began (RFC 3339).
    pub at: String,
    pub unread: u64,
}

/// `GET /launcher/chat/conversations`.
#[derive(Serialize)]
pub struct Inbox {
    pub conversations: Vec<Summary>,
    /// The unread messages of all of them together.
    pub unread: u64,
    /// Where the launcher keeps its open answer (`GET /launcher/chat/events`): the API's own
    /// address, past the website's proxy, which would run for as long as it is open.
    pub events_url: String,
}

/// `GET /launcher/chat/conversations/{id}`: the conversation as `GET /chat/conversations/{id}`
/// answers it, with its latest messages (oldest first) and the asker's unread count.
#[derive(Serialize)]
pub struct Thread {
    #[serde(flatten)]
    pub view: View,
    pub messages: Vec<Line>,
    pub unread: u64,
}
