// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! What plans and subscriptions answer.

use serde::Serialize;

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct Plan {
    pub id: String,
    pub name: String,
    pub max_servers: Option<i32>,
    pub max_assets: Option<i32>,
    pub max_asset_bytes: Option<i64>,
    pub max_slots: Option<i32>,
    pub monthly_upvotes: i32,
    pub price_cents: i32,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Usage {
    pub servers: i64,
    pub assets: i64,
    pub asset_bytes: i64,
    pub online_servers: i64,
}

#[derive(Serialize)]
pub struct Subscription {
    pub plan: Plan,
    pub usage: Usage,
}
