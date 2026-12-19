// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The quotas' SQL.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::Usage;

/// Locks the user's row until the transaction ends: two requests that both check a cap and then
/// create something run one after the other, so neither can slip past it.
pub async fn lock_account(tx: &mut PgConnection, user_id: Uuid) -> sqlx::Result<()> {
    sqlx::query("SELECT 1 FROM users WHERE id = $1 FOR UPDATE")
        .bind(user_id)
        .execute(tx)
        .await?;
    Ok(())
}

/// What the user has: servers, assets, the bytes of every asset version, servers online.
pub async fn usage(db: &PgPool, user_id: Uuid) -> sqlx::Result<Usage> {
    sqlx::query_as::<_, Usage>(
        "SELECT (SELECT count(*) FROM servers WHERE owner_id = $1) AS servers, \
                (SELECT count(*) FROM assets WHERE owner_id = $1) AS assets, \
                (SELECT coalesce(sum(v.size), 0)::bigint FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.owner_id = $1) AS asset_bytes, \
                (SELECT count(*) FROM servers s JOIN server_leases l ON l.server_id = s.id WHERE s.owner_id = $1 AND l.expires_at > now()) AS online_servers",
    )
    .bind(user_id)
    .fetch_one(db)
    .await
}
