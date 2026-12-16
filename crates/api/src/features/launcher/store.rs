// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The launcher's SQL: reads of other features' tables (leases, tickets) it answers with.

use sqlx::PgPool;
use uuid::Uuid;

/// The key of a server's live lease, if it runs and reported one.
pub async fn server_key(db: &PgPool, server: Uuid) -> sqlx::Result<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "SELECT encode(transport_key, 'hex') FROM server_leases WHERE server_id = $1 AND expires_at > now()",
    )
    .bind(server)
    .fetch_optional(db)
    .await?
    .flatten())
}

/// A support ticket's number.
pub async fn ticket_number(db: &PgPool, ticket: Uuid) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT number FROM tickets WHERE id = $1")
        .bind(ticket)
        .fetch_one(db)
        .await
}
