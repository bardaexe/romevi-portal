// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! What the telemetry token request reads and answers.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Deserialize)]
pub struct TokenRequest {
    /// The game server's portal id.
    pub server: Uuid,
}

#[derive(Serialize)]
pub struct TelemetryToken {
    pub token: String,
    pub expires_in: i64,
    /// Where the game sends batches.
    pub url: String,
}
