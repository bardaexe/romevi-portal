// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What `/quotas` answers.

use serde::Serialize;

/// The caps, the same for every account.
#[derive(Serialize)]
pub struct Limits {
    pub servers: i64,
    pub upload_bytes: i64,
}

/// What the account has.
#[derive(Serialize, sqlx::FromRow)]
pub struct Usage {
    pub servers: i64,
    pub assets: i64,
    pub asset_bytes: i64,
    pub online_servers: i64,
}

#[derive(Serialize)]
pub struct Quotas {
    pub limits: Limits,
    pub usage: Usage,
}
