// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The benchmark's SQL: contributions and excluded accounts.

use serde_json::Value;
use sqlx::PgPool;
use uuid::Uuid;

use super::model::Mine;

/// The stored contributions (id, account, payload), all of them or one build's.
pub async fn records(
    db: &PgPool,
    build: Option<(&str, &str)>,
) -> sqlx::Result<Vec<(Uuid, Uuid, Value)>> {
    match build {
        Some((channel, build)) => {
            sqlx::query_as("SELECT id, user_id, payload FROM bench_contributions WHERE channel = $1 AND build = $2")
                .bind(channel)
                .bind(build)
                .fetch_all(db)
                .await
        }
        None => {
            sqlx::query_as("SELECT id, user_id, payload FROM bench_contributions")
                .fetch_all(db)
                .await
        }
    }
}

pub async fn excluded(db: &PgPool, user: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM bench_exclusions WHERE user_id = $1)")
        .bind(user)
        .fetch_one(db)
        .await
}

/// Whether another account shared exactly these readings for the build.
pub async fn copied(
    db: &PgPool,
    channel: &str,
    build: &str,
    fps: &str,
    user: Uuid,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM bench_contributions WHERE channel = $1 AND build = $2 AND fps = $3 AND user_id <> $4)",
    )
    .bind(channel)
    .bind(build)
    .bind(fps)
    .bind(user)
    .fetch_one(db)
    .await
}

pub struct Contribution<'a> {
    pub id: Uuid,
    pub user: Uuid,
    pub key: &'a str,
    pub channel: &'a str,
    pub build: &'a str,
    pub fps: Option<&'a str>,
    pub payload: &'a Value,
}

/// Keeps the session. A newer one under the same key replaces the older one, and takes a new id
/// so it counts as the account's most recent. Answers the stored id and whether it was new.
pub async fn upsert(db: &PgPool, contribution: Contribution<'_>) -> sqlx::Result<(Uuid, bool)> {
    sqlx::query_as(
        "INSERT INTO bench_contributions (id, user_id, contribution_key, channel, build, fps, payload) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (user_id, contribution_key) DO UPDATE SET id = EXCLUDED.id, fps = EXCLUDED.fps, \
         payload = EXCLUDED.payload, created_at = now() \
         RETURNING id, (xmax = 0)",
    )
    .bind(contribution.id)
    .bind(contribution.user)
    .bind(contribution.key)
    .bind(contribution.channel)
    .bind(contribution.build)
    .bind(contribution.fps)
    .bind(contribution.payload)
    .fetch_one(db)
    .await
}

/// What the account shared, newest first.
pub async fn mine(db: &PgPool, user: Uuid) -> sqlx::Result<Vec<Mine>> {
    sqlx::query_as::<_, Mine>(
        "SELECT id, channel, build, payload->>'bv' AS version, payload->>'gpu' AS gpu, \
         (payload->>'len')::bigint AS seconds, created_at FROM bench_contributions \
         WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1000",
    )
    .bind(user)
    .fetch_all(db)
    .await
}

/// Removes everything the account shared; how many sessions.
pub async fn delete_mine(db: &PgPool, user: Uuid) -> sqlx::Result<u64> {
    let removed = sqlx::query("DELETE FROM bench_contributions WHERE user_id = $1")
        .bind(user)
        .execute(db)
        .await?
        .rows_affected();
    Ok(removed)
}

/// Excludes the account and removes its sessions; None when there is no such account, else how
/// many sessions went.
pub async fn exclude(db: &PgPool, user: Uuid) -> sqlx::Result<Option<u64>> {
    let mut tx = db.begin().await?;
    let known: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
        .bind(user)
        .fetch_one(&mut *tx)
        .await?;
    if !known {
        return Ok(None);
    }
    sqlx::query("INSERT INTO bench_exclusions (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user)
        .execute(&mut *tx)
        .await?;
    let removed = sqlx::query("DELETE FROM bench_contributions WHERE user_id = $1")
        .bind(user)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    Ok(Some(removed))
}

pub async fn include(db: &PgPool, user: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM bench_exclusions WHERE user_id = $1")
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}
