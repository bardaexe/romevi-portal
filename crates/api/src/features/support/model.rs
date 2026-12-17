// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What tickets are sent as and read back as.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Serialize, sqlx::FromRow)]
pub struct Ticket {
    pub id: Uuid,
    pub number: i64,
    pub subject: String,
    pub category: String,
    pub status: String,
    pub username: String,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    pub updated_at: OffsetDateTime,
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Message {
    id: Uuid,
    staff: bool,
    author: Option<String>,
    body: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Serialize)]
pub struct TicketDetail {
    #[serde(flatten)]
    pub ticket: Ticket,
    pub messages: Vec<Message>,
}

#[derive(Deserialize)]
pub struct NewTicket {
    pub subject: String,
    pub category: String,
    pub body: String,
}

#[derive(Deserialize)]
pub struct Reply {
    pub body: String,
}

#[derive(Deserialize)]
pub struct StaffQuery {
    pub status: Option<String>,
    #[serde(default)]
    pub offset: i64,
}
