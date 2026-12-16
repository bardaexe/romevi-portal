// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The OAuth server's SQL: one-time codes, grants (one per signed-in device) and access tokens.

use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

/// Housekeeping (`app::jobs`): expired codes, access tokens and grants.
pub const CLEANUP: &[(&str, &str)] = &[
    (
        "oauth codes",
        "DELETE FROM oauth_codes WHERE expires_at < now()",
    ),
    (
        "oauth access tokens",
        "DELETE FROM oauth_access_tokens WHERE expires_at < now()",
    ),
    (
        "oauth grants",
        "DELETE FROM oauth_grants WHERE expires_at < now()",
    ),
];

/// A code waiting for its exchange.
pub struct NewCode<'a> {
    pub hash: &'a [u8],
    pub client_id: &'a str,
    pub user_id: Uuid,
    pub challenge: &'a str,
    pub redirect_uri: &'a str,
    pub scope: &'a str,
    pub seconds: i64,
}

pub async fn insert_code(db: &PgPool, code: NewCode<'_>) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_codes (code_hash, client_id, user_id, challenge, redirect_uri, scope, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(secs => $7))",
    )
    .bind(code.hash)
    .bind(code.client_id)
    .bind(code.user_id)
    .bind(code.challenge)
    .bind(code.redirect_uri)
    .bind(code.scope)
    .bind(code.seconds as f64)
    .execute(db)
    .await?;
    Ok(())
}

/// What a code was issued for.
pub struct IssuedCode {
    pub client_id: String,
    pub user_id: Uuid,
    pub challenge: String,
    pub redirect_uri: String,
    pub scope: String,
}

/// Takes a live code, in one statement, so a code works once even when two requests race.
pub async fn take_code(db: &PgPool, hash: &[u8]) -> sqlx::Result<Option<IssuedCode>> {
    let row: Option<(String, Uuid, String, String, String)> = sqlx::query_as(
        "DELETE FROM oauth_codes WHERE code_hash = $1 AND expires_at > now() \
         RETURNING client_id, user_id, challenge, redirect_uri, scope",
    )
    .bind(hash)
    .fetch_optional(db)
    .await?;
    Ok(row.map(
        |(client_id, user_id, challenge, redirect_uri, scope)| IssuedCode {
            client_id,
            user_id,
            challenge,
            redirect_uri,
            scope,
        },
    ))
}

/// A grant for a newly signed-in device.
pub struct NewGrant<'a> {
    pub id: Uuid,
    pub user_id: Uuid,
    pub client_id: &'a str,
    pub scope: &'a str,
    pub device: Option<&'a str>,
    pub refresh_hash: &'a [u8],
    pub idle_days: i64,
}

/// Keeps the grant, and drops the account's oldest grants for the client past `keep`.
pub async fn insert_grant(
    db: &mut PgConnection,
    grant: NewGrant<'_>,
    keep: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_grants (id, user_id, client_id, scope, device, refresh_hash, expires_at) \
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(days => $7))",
    )
    .bind(grant.id)
    .bind(grant.user_id)
    .bind(grant.client_id)
    .bind(grant.scope)
    .bind(grant.device)
    .bind(grant.refresh_hash)
    .bind(grant.idle_days as i32)
    .execute(&mut *db)
    .await?;
    sqlx::query(
        "DELETE FROM oauth_grants WHERE id IN (SELECT id FROM oauth_grants WHERE user_id = $1 AND client_id = $2 \
         ORDER BY last_seen_at DESC OFFSET $3)",
    )
    .bind(grant.user_id)
    .bind(grant.client_id)
    .bind(keep)
    .execute(db)
    .await?;
    Ok(())
}

pub async fn insert_access_token<'e>(
    db: impl PgExecutor<'e>,
    hash: &[u8],
    grant: Uuid,
    seconds: i64,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO oauth_access_tokens (token_hash, grant_id, expires_at) \
         VALUES ($1, $2, now() + make_interval(secs => $3))",
    )
    .bind(hash)
    .bind(grant)
    .bind(seconds as f64)
    .execute(db)
    .await?;
    Ok(())
}

/// A grant a refresh token was rotated on: its id, account and scope.
pub type Rotated = (Uuid, Uuid, String);

/// Rotates a live refresh token, in one statement: of two requests with the same token, one wins.
pub async fn rotate_refresh(
    db: &mut PgConnection,
    old: &[u8],
    new: &[u8],
    client_id: &str,
    idle_days: i64,
) -> sqlx::Result<Option<Rotated>> {
    sqlx::query_as(
        "UPDATE oauth_grants SET previous_refresh_hash = refresh_hash, refresh_hash = $2, last_seen_at = now(), \
         expires_at = now() + make_interval(days => $4) \
         WHERE refresh_hash = $1 AND client_id = $3 AND expires_at > now() RETURNING id, user_id, scope",
    )
    .bind(old)
    .bind(new)
    .bind(client_id)
    .bind(idle_days as i32)
    .fetch_optional(db)
    .await
}

/// Ends the grant whose previous refresh token this was (it was copied); its account.
pub async fn end_reused(db: &mut PgConnection, old: &[u8]) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar(
        "DELETE FROM oauth_grants WHERE previous_refresh_hash = $1 RETURNING user_id",
    )
    .bind(old)
    .fetch_optional(db)
    .await
}

/// Ends the grant a refresh or access token belongs to.
pub async fn revoke(db: &PgPool, hash: &[u8]) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM oauth_grants WHERE refresh_hash = $1 \
         OR id = (SELECT grant_id FROM oauth_access_tokens WHERE token_hash = $1)",
    )
    .bind(hash)
    .execute(db)
    .await?;
    Ok(())
}
