// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The plans' SQL.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{Plan, Usage};

const PLAN_COLUMNS: &str = "p.id, p.name, p.max_servers, p.max_assets, p.max_asset_bytes, p.max_slots, p.monthly_upvotes, p.price_cents";

/// The plans anyone may see, in their order.
pub async fn public(db: &PgPool) -> sqlx::Result<Vec<Plan>> {
    sqlx::query_as::<_, Plan>(&format!(
        "SELECT {PLAN_COLUMNS} FROM plans p WHERE p.public ORDER BY p.sort, p.price_cents"
    ))
    .fetch_all(db)
    .await
}

/// The user's plan, locking the user's row until the transaction ends: two requests that both
/// check a limit and then create something run one after the other, so neither can slip past it.
pub async fn plan_for_update(tx: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Plan> {
    sqlx::query_as::<_, Plan>(&format!(
        "SELECT {PLAN_COLUMNS} FROM users u JOIN plans p ON p.id = u.plan_id WHERE u.id = $1 FOR UPDATE OF u"
    ))
    .bind(user_id)
    .fetch_one(tx)
    .await
}

pub async fn plan_of(db: &PgPool, user_id: Uuid) -> sqlx::Result<Plan> {
    sqlx::query_as::<_, Plan>(&format!(
        "SELECT {PLAN_COLUMNS} FROM users u JOIN plans p ON p.id = u.plan_id WHERE u.id = $1"
    ))
    .bind(user_id)
    .fetch_one(db)
    .await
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
