// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the admin endpoints read and answer.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct AdminUser {
    id: Uuid,
    username: String,
    email: Option<String>,
    nickname: String,
    roles: Vec<String>,
    plan_id: String,
    disabled: bool,
    servers: i64,
    avatar_url: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Deserialize)]
pub struct UserQuery {
    pub q: Option<String>,
    #[serde(default)]
    pub offset: i64,
}

#[derive(Deserialize)]
pub struct UserPatch {
    pub roles: Option<Vec<String>>,
    pub plan_id: Option<String>,
    pub disabled: Option<bool>,
    /// Takes the profile picture down.
    #[serde(default)]
    pub remove_avatar: bool,
}

#[derive(Deserialize)]
pub struct PlanBody {
    pub name: String,
    pub max_servers: Option<i32>,
    pub max_assets: Option<i32>,
    pub max_asset_bytes: Option<i64>,
    pub max_slots: Option<i32>,
    #[serde(default)]
    pub monthly_upvotes: i32,
    #[serde(default)]
    pub price_cents: i32,
    #[serde(default = "yes")]
    pub public: bool,
    #[serde(default)]
    pub sort: i32,
}

fn yes() -> bool {
    true
}
