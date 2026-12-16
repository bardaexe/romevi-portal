// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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
