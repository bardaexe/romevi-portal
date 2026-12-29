// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the panel's endpoints take and answer.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::OffsetDateTime;
use uuid::Uuid;

use super::relay::Order;

/// The orders a part of the server takes with it.
#[derive(Serialize)]
pub struct Orders {
    pub orders: Vec<Order>,
}

/// A browser's order.
#[derive(Deserialize)]
pub struct Give {
    pub kind: String,
    #[serde(default)]
    pub args: Value,
}

/// The panel before anything is asked of the server.
#[derive(Serialize)]
pub struct Overview {
    pub id: Uuid,
    pub name: String,
    /// The one who asks owns the server.
    pub owner: bool,
    /// What they may do.
    pub rights: Vec<String>,
    /// What the running server says of itself; none while it is not there.
    pub server: Option<PartState>,
    /// What its keeper says; none without one.
    pub keeper: Option<PartState>,
}

/// One part's own word.
#[derive(Serialize)]
pub struct PartState {
    /// It speaks the form of orders this portal does.
    pub current: bool,
    /// The rights the server's owner lets the portal use.
    pub allowed: Vec<String>,
    pub statistics: bool,
    pub state: Value,
}

/// Someone the owner added.
#[derive(Serialize, sqlx::FromRow)]
pub struct Person {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub rights: Vec<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub added_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct AddPerson {
    pub username: String,
    pub rights: Vec<String>,
}

#[derive(Deserialize)]
pub struct Rights {
    pub rights: Vec<String>,
}

/// A server someone else shared.
#[derive(Serialize, sqlx::FromRow)]
pub struct Shared {
    pub id: Uuid,
    pub name: String,
    pub owner: String,
    pub rights: Vec<String>,
    pub online: bool,
}

/// One line of the log.
#[derive(Serialize, sqlx::FromRow)]
pub struct Logged {
    pub id: Uuid,
    /// None once their account is gone.
    pub username: Option<String>,
    pub action: String,
    pub target: String,
    pub outcome: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
}

/// Lines before this one.
#[derive(Deserialize)]
pub struct Before {
    pub before: Option<Uuid>,
}

#[derive(Deserialize)]
pub struct Days {
    pub days: Option<i32>,
}

/// What a run of the server sends of its hours.
#[derive(Deserialize)]
pub struct Figures {
    pub run: Uuid,
    pub hours: Vec<Hour>,
}

/// The sums of one hour; what a part does not count is 0.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default)]
pub struct Hour {
    /// Unix seconds at which it began, by 3600.
    pub hour: i64,
    pub seconds: i32,
    pub player_seconds: i64,
    pub players_max: i32,
    pub joined: i32,
    pub left_quit: i32,
    pub left_crashed: i32,
    pub left_launcher: i32,
    pub left_lost: i32,
    pub answers: i64,
    pub answer_micros: i64,
    pub script_millis: i64,
    pub memory_max: i64,
    pub crashes: i32,
}

/// The sums of an hour, or of a day, as the page draws them.
#[derive(Serialize, sqlx::FromRow)]
pub struct Bucket {
    #[serde(with = "time::serde::rfc3339")]
    pub at: OffsetDateTime,
    pub seconds: i64,
    pub player_seconds: i64,
    pub players_max: i32,
    pub joined: i64,
    pub left_quit: i64,
    pub left_crashed: i64,
    pub left_launcher: i64,
    pub left_lost: i64,
    pub answers: i64,
    pub answer_micros: i64,
    pub script_millis: i64,
    pub memory_max: i64,
    pub crashes: i64,
}
