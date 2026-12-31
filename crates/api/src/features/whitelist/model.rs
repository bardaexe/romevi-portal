// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the whitelist's endpoints take and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

/// What a server's lease says of its whitelist.
#[derive(Serialize)]
pub struct Told {
    pub enabled: bool,
    pub revision: String,
}

/// A server's whitelist without its players.
#[derive(sqlx::FromRow)]
pub struct State {
    pub enabled: bool,
    pub message: String,
    pub locked: bool,
    /// Another one after every change of what the server takes.
    pub revision: String,
    pub taken: Option<String>,
}

/// What of the list is shown.
#[derive(Deserialize)]
pub struct Look {
    pub q: Option<String>,
    #[serde(default)]
    pub offset: i64,
}

/// The whitelist as the staff see it: a page of its players.
#[derive(Serialize)]
pub struct Shown {
    pub enabled: bool,
    pub message: String,
    /// Only the server's console changes it.
    pub locked: bool,
    /// The server took this very list.
    pub taken: bool,
    /// The server took one at some time: its build knows whitelists.
    pub known: bool,
    /// The players the search found.
    pub total: i64,
    pub players: Vec<Player>,
}

/// Someone on the list.
#[derive(Serialize, sqlx::FromRow)]
pub struct Player {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub note: String,
    #[serde(with = "time::serde::rfc3339::option")]
    pub ends_at: Option<OffsetDateTime>,
    /// Who added them; null for the server's console and an account that is gone.
    pub added_by: Option<String>,
    pub by_console: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
}

/// What to change; what is left out stays.
#[derive(Deserialize)]
pub struct Set {
    pub enabled: Option<bool>,
    pub message: Option<String>,
}

/// Players to add, by username or account id.
#[derive(Deserialize)]
pub struct Add {
    pub names: Vec<String>,
    #[serde(flatten)]
    pub about: About,
}

/// What the staff keep with a player.
#[derive(Deserialize)]
pub struct About {
    #[serde(default)]
    pub note: String,
    #[serde(default, with = "time::serde::rfc3339::option")]
    pub ends_at: Option<OffsetDateTime>,
}

#[derive(Serialize)]
pub struct Added {
    pub added: usize,
    /// They were on it already, and stay as they are.
    pub already: usize,
    /// The names no account has.
    pub unknown: Vec<String>,
}

#[derive(Deserialize)]
pub struct Remove {
    #[serde(default)]
    pub kick: bool,
}

#[derive(Serialize)]
pub struct Removed {
    /// The server removed them from the game.
    pub kicked: bool,
}

/// The list as the game server takes it.
#[derive(Serialize)]
pub struct Taken {
    pub enabled: bool,
    pub revision: String,
    pub message: String,
    /// The people of the server's panel, who always get in, as its owner does.
    pub staff: Vec<Uuid>,
    pub players: Vec<Allowed>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Allowed {
    pub account: Uuid,
    pub name: String,
    /// Unix seconds; null for no end.
    pub until: Option<i64>,
}

/// A change from the server's console.
#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "lowercase")]
pub enum Change {
    On,
    Off,
    Add {
        name: String,
        /// How long they stay on it; none for good.
        seconds: Option<i64>,
    },
    Remove {
        name: String,
    },
}
