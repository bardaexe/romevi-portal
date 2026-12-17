// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a profile is read from and answers.

use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
pub struct Row {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    pub roles: Vec<String>,
    pub created_at: OffsetDateTime,
    pub about: String,
    pub show_about: String,
    pub show_servers: String,
    pub show_assets: String,
    pub friend_requests: String,
    pub messages: String,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct ServerCard {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub region: String,
    pub online: bool,
    pub players: Option<i32>,
    pub max_players: Option<i32>,
    #[serde(skip)]
    pub icon: Option<String>,
    #[sqlx(skip)]
    pub icon_url: Option<String>,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct AssetCard {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize, Default)]
pub struct Relation {
    /// Your own profile.
    pub me: bool,
    /// `none`, `friends`, `outgoing` (you asked) or `incoming` (they asked).
    pub friend: &'static str,
    /// You blocked them.
    pub blocked: bool,
    /// A friend request would be taken.
    pub can_request: bool,
    /// You can write to them directly.
    pub can_message: bool,
}

#[derive(Serialize)]
pub struct Profile {
    pub id: Uuid,
    pub username: String,
    pub nickname: String,
    pub avatar_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    pub joined: OffsetDateTime,
    /// ROME VI staff (support).
    pub staff: bool,
    /// Null: hidden from you. Empty: not written.
    pub about: Option<String>,
    pub servers: Option<Vec<ServerCard>>,
    pub assets: Option<Vec<AssetCard>>,
    /// Null when signed out.
    pub relation: Option<Relation>,
}

/// How the viewer and the profile's owner stand.
pub struct Standing {
    pub me: bool,
    pub friend: &'static str,
    pub i_blocked: bool,
    pub they_blocked: bool,
}
