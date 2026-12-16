// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The admin's SQL: accounts as staff see them, and the plans table.

use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use super::model::{AdminUser, PlanBody, UserPatch};
use crate::features::plans::Plan;
use crate::identity::user::AVATAR_URL_SQL;

/// The newest 100 accounts whose username, email or nickname is like `pattern` (all when None).
pub async fn users(
    db: &PgPool,
    pattern: Option<String>,
    offset: i64,
) -> sqlx::Result<Vec<AdminUser>> {
    sqlx::query_as::<_, AdminUser>(&format!(
        "SELECT u.id, u.username::text AS username, u.email::text AS email, u.nickname, u.roles, u.plan_id, \
         u.disabled_at IS NOT NULL AS disabled, (SELECT count(*) FROM servers s WHERE s.owner_id = u.id) AS servers, \
         {AVATAR_URL_SQL} AS avatar_url, u.created_at \
         FROM users u WHERE $1::text IS NULL OR u.username::text ILIKE $1 OR u.email::text ILIKE $1 OR u.nickname ILIKE $1 \
         ORDER BY u.created_at DESC LIMIT 100 OFFSET $2",
    ))
    .bind(pattern)
    .bind(offset)
    .fetch_all(db)
    .await
}

/// Takes the profile picture down; answers its tag, if there was one.
pub async fn take_avatar(db: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<String>> {
    let old: Option<Option<String>> = sqlx::query_scalar(
        "WITH old AS (SELECT avatar FROM users WHERE id = $1 FOR UPDATE) \
         UPDATE users SET avatar = NULL WHERE id = $1 RETURNING (SELECT avatar FROM old)",
    )
    .bind(id)
    .fetch_optional(db)
    .await?;
    Ok(old.flatten())
}

/// Sets what the patch names; whether the account exists.
pub async fn update_user(db: &mut PgConnection, id: Uuid, patch: &UserPatch) -> sqlx::Result<bool> {
    let changed = sqlx::query(
        "UPDATE users SET roles = coalesce($2, roles), plan_id = coalesce($3, plan_id), \
         disabled_at = CASE WHEN $4::bool IS NULL THEN disabled_at WHEN $4 THEN coalesce(disabled_at, now()) ELSE NULL END, \
         updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(&patch.roles)
    .bind(&patch.plan_id)
    .bind(patch.disabled)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// A disabled account is signed out everywhere and its servers go offline.
pub async fn sign_out_everywhere(db: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1")
        .bind(id)
        .execute(&mut *db)
        .await?;
    sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
        .bind(id)
        .execute(&mut *db)
        .await?;
    sqlx::query(
        "DELETE FROM server_leases l USING servers s WHERE l.server_id = s.id AND s.owner_id = $1",
    )
    .bind(id)
    .execute(db)
    .await?;
    Ok(())
}

/// Creates or replaces a plan.
pub async fn upsert_plan(db: &PgPool, id: &str, body: &PlanBody) -> sqlx::Result<Plan> {
    sqlx::query_as::<_, Plan>(
        "INSERT INTO plans AS p (id, name, max_servers, max_assets, max_asset_bytes, max_slots, monthly_upvotes, price_cents, public, sort) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) \
         ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name, max_servers = EXCLUDED.max_servers, max_assets = EXCLUDED.max_assets, \
         max_asset_bytes = EXCLUDED.max_asset_bytes, max_slots = EXCLUDED.max_slots, monthly_upvotes = EXCLUDED.monthly_upvotes, \
         price_cents = EXCLUDED.price_cents, public = EXCLUDED.public, sort = EXCLUDED.sort \
         RETURNING p.id, p.name, p.max_servers, p.max_assets, p.max_asset_bytes, p.max_slots, p.monthly_upvotes, p.price_cents",
    )
    .bind(id)
    .bind(body.name.trim())
    .bind(body.max_servers)
    .bind(body.max_assets)
    .bind(body.max_asset_bytes)
    .bind(body.max_slots)
    .bind(body.monthly_upvotes)
    .bind(body.price_cents)
    .bind(body.public)
    .bind(body.sort)
    .fetch_one(db)
    .await
}
