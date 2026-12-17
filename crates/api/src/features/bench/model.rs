// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the benchmark endpoints answer.

use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use super::aggregate;

#[derive(Serialize)]
pub struct Accepted {
    pub id: Uuid,
    /// The row this session counts in, with that row's level.
    pub row: Option<aggregate::Placement>,
    /// A session already shared under the same build and setup was replaced.
    pub replaced: bool,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Mine {
    id: Uuid,
    channel: String,
    build: String,
    version: Option<String>,
    gpu: Option<String>,
    seconds: Option<i64>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}
