// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What profile sharing reads and answers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use time::OffsetDateTime;
use uuid::Uuid;

/// What the portal holds of a player, for answers.
#[derive(sqlx::FromRow)]
pub struct Person {
    pub email: Option<String>,
    pub email_verified: bool,
    pub about: String,
}

#[derive(Deserialize)]
pub struct AskPlayers {
    pub instance_id: Uuid,
    /// The players' portal account ids (the `sub` of their join tickets).
    pub accounts: Vec<Uuid>,
}

#[derive(sqlx::FromRow)]
pub struct PlayerRow {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_path: Option<String>,
}

/// Who a player is, for every server they join.
#[derive(Serialize)]
pub struct Player {
    pub account: Uuid,
    pub username: String,
    pub nickname: String,
    /// The profile picture's full address, when there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

#[derive(Serialize)]
pub struct Players {
    /// Those of the accounts asked about that are on the server now.
    pub players: Vec<Player>,
}

#[derive(Deserialize)]
pub struct Ask {
    pub instance_id: Uuid,
    /// The player's portal account id (the `sub` of their join ticket).
    pub account: String,
    pub fields: Vec<String>,
    /// Whether the player's launcher can show a prompt (it said so on its lease). False: the
    /// stored decisions only.
    #[serde(default = "yes")]
    pub prompt: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize)]
pub struct Pending {
    pub id: Uuid,
    /// The fields the player is asked about.
    pub fields: Vec<&'static str>,
    pub expires_in: i64,
}

#[derive(Serialize)]
pub struct Asked {
    /// The fields shared now, with their values.
    pub profile: Map<String, Value>,
    /// The fields not shared now.
    pub refused: Vec<&'static str>,
    /// The player is being asked: read the answer with `/game/profiles/poll`.
    pub request: Option<Pending>,
}

#[derive(Deserialize)]
pub struct Poll {
    pub instance_id: Uuid,
    pub ids: Vec<Uuid>,
}

#[derive(Serialize)]
pub struct Polled {
    pub id: Uuid,
    /// `pending` while the player may still answer; `done` with the answer.
    pub status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<Vec<&'static str>>,
}

#[derive(Serialize)]
pub struct PollAnswer {
    /// This server's requests among those asked about; an id it does not have is left out.
    pub requests: Vec<Polled>,
}

#[derive(Serialize)]
pub struct PromptServer {
    pub id: Uuid,
    /// The server's name as the portal lists it.
    pub name: String,
}

#[derive(Serialize)]
pub struct Prompt {
    pub id: Uuid,
    pub server: PromptServer,
    /// The fields to ask about, in display order.
    pub fields: Vec<String>,
    /// Whether the player's email is verified (an unverified one cannot be shared).
    pub email_verified: bool,
    /// Seconds left to answer.
    pub expires_in: i64,
}

/// A request as its player's launcher reads it.
#[derive(sqlx::FromRow)]
pub struct PromptRow {
    pub server_id: Uuid,
    pub name: String,
    pub ask: Vec<String>,
    pub pending: bool,
    pub expires_in: i64,
}

#[derive(Deserialize)]
pub struct Answer {
    /// The fields the player shares; every other field asked is refused.
    #[serde(default)]
    pub share: Vec<String>,
    /// "Don't ask again for this server": what is not shared becomes `never`, for every field.
    #[serde(default)]
    pub never_ask: bool,
    /// Closed without an answer: nothing is stored, and the request ends now.
    #[serde(default)]
    pub dismiss: bool,
}

#[derive(Serialize)]
pub struct Shares {
    pub server_id: Uuid,
    /// The server's name as the portal lists it.
    pub name: String,
    /// Each field's decision: `shared`, `refused` or `never`; a field left out is undecided.
    pub fields: BTreeMap<String, String>,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

/// What the launcher reads before a join.
#[derive(Serialize)]
pub struct LauncherShares {
    /// Only a confirmed address is ever given to a server.
    pub email_verified: bool,
    pub servers: Vec<Shares>,
}

#[derive(Deserialize)]
pub struct Set {
    pub field: String,
    /// `shared` or `refused`.
    pub decision: String,
}
