// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The accounts' SQL: users, sessions, email tokens, and the launcher grants listed on the
//! account page.

use futures::Stream;
use sqlx::{PgConnection, PgExecutor, PgPool};
use uuid::Uuid;

use super::model::{LauncherSignIn, SessionInfo};
use crate::identity::Privacy;
use crate::platform::error::{ApiError, ApiResult, is_unique};

/// Housekeeping (`app::jobs`): email tokens a week after they expire.
pub const CLEANUP: &[(&str, &str)] = &[(
    "email tokens",
    "DELETE FROM email_tokens WHERE expires_at < now() - interval '7 days'",
)];

/// Maps a unique-index violation on `users` to the field that is taken.
pub fn taken(error: sqlx::Error) -> ApiError {
    if is_unique(&error, "users_username_key") {
        ApiError::conflict("username_taken", "that username is taken")
    } else if is_unique(&error, "users_email_key") {
        ApiError::conflict("email_taken", "an account already uses that email")
    } else {
        error.into()
    }
}

pub struct NewUser<'a> {
    pub id: Uuid,
    pub username: &'a str,
    pub email: &'a str,
    pub nickname: &'a str,
    pub password_hash: &'a str,
}

pub async fn insert_user(db: &PgPool, user: NewUser<'_>) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO users (id, username, email, nickname, password_hash, adult_confirmed_at) \
         VALUES ($1, $2, $3, $4, $5, now())",
    )
    .bind(user.id)
    .bind(user.username)
    .bind(user.email)
    .bind(user.nickname)
    .bind(user.password_hash)
    .execute(db)
    .await
    .map_err(taken)?;
    Ok(())
}

/// The account a login names (username or email): its id, password hash and whether it is
/// disabled.
pub async fn login(db: &PgPool, login: &str) -> ApiResult<Option<(Uuid, Option<String>, bool)>> {
    Ok(sqlx::query_as(
        "SELECT id, password_hash, disabled_at IS NOT NULL FROM users WHERE username = $1 OR email = $1",
    )
    .bind(login)
    .fetch_optional(db)
    .await?)
}

pub async fn password_hash(db: &PgPool, user: Uuid) -> ApiResult<Option<String>> {
    Ok(
        sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
            .bind(user)
            .fetch_one(db)
            .await?,
    )
}

pub async fn username_exists(db: &PgPool, username: &str) -> ApiResult<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE username = $1)")
            .bind(username)
            .fetch_one(db)
            .await?,
    )
}

pub async fn email_exists(db: &PgPool, email: &str) -> ApiResult<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE email = $1)")
            .bind(email)
            .fetch_one(db)
            .await?,
    )
}

pub async fn enabled_by_email(db: &PgPool, email: &str) -> ApiResult<Option<Uuid>> {
    Ok(
        sqlx::query_scalar("SELECT id FROM users WHERE email = $1 AND disabled_at IS NULL")
            .bind(email)
            .fetch_optional(db)
            .await?,
    )
}

// ---- Email tokens ---------------------------------------------------------------------------

/// What an emailed link is for, and how long it holds.
#[derive(Clone, Copy)]
pub enum Purpose {
    /// Confirms an address: 24 hours.
    Verify,
    /// Sets a new password: one hour.
    Reset,
}

pub async fn insert_email_token(
    db: &PgPool,
    hash: &[u8],
    user: Uuid,
    purpose: Purpose,
    email: &str,
) -> ApiResult<()> {
    let sql = match purpose {
        Purpose::Verify => {
            "INSERT INTO email_tokens (token_hash, user_id, purpose, email, expires_at) \
             VALUES ($1, $2, 'verify', $3, now() + interval '24 hours')"
        }
        Purpose::Reset => {
            "INSERT INTO email_tokens (token_hash, user_id, purpose, email, expires_at) \
             VALUES ($1, $2, 'reset', $3, now() + interval '1 hour')"
        }
    };
    sqlx::query(sql)
        .bind(hash)
        .bind(user)
        .bind(email)
        .execute(db)
        .await?;
    Ok(())
}

/// Uses a live confirmation link: its account and address.
pub async fn take_verify_token(
    db: &mut PgConnection,
    hash: &[u8],
) -> ApiResult<Option<(Uuid, String)>> {
    Ok(sqlx::query_as(
        "UPDATE email_tokens SET used_at = now() WHERE token_hash = $1 AND purpose = 'verify' \
         AND used_at IS NULL AND expires_at > now() RETURNING user_id, email::text",
    )
    .bind(hash)
    .fetch_optional(db)
    .await?)
}

/// Marks the address confirmed, if the account still has it; whether it did.
pub async fn mark_verified(db: &mut PgConnection, user: Uuid, email: &str) -> ApiResult<bool> {
    let changed = sqlx::query(
        "UPDATE users SET email_verified_at = now(), updated_at = now() WHERE id = $1 AND email = $2",
    )
    .bind(user)
    .bind(email)
    .execute(db)
    .await?
    .rows_affected();
    Ok(changed > 0)
}

/// Uses a live reset link, if the account still has the address it was sent to: its account,
/// address and the account's username.
pub async fn take_reset_token(
    db: &mut PgConnection,
    hash: &[u8],
) -> ApiResult<Option<(Uuid, String, String)>> {
    Ok(sqlx::query_as(
        "UPDATE email_tokens t SET used_at = now() FROM users u WHERE t.token_hash = $1 AND t.purpose = 'reset' \
         AND t.used_at IS NULL AND t.expires_at > now() AND u.id = t.user_id AND u.email = t.email \
         RETURNING t.user_id, t.email::text, u.username::text",
    )
    .bind(hash)
    .fetch_optional(db)
    .await?)
}

/// The new password from a reset link, which also confirms the address it was sent to; every
/// session and launcher sign-in ends, and the account's other reset links stop working.
pub async fn reset_password(
    db: &mut PgConnection,
    user: Uuid,
    password_hash: &str,
    email: &str,
) -> ApiResult<()> {
    sqlx::query(
        "UPDATE users SET password_hash = $2, updated_at = now(), \
         email_verified_at = CASE WHEN email = $3 THEN coalesce(email_verified_at, now()) ELSE email_verified_at END \
         WHERE id = $1",
    )
    .bind(user)
    .bind(password_hash)
    .bind(email)
    .execute(&mut *db)
    .await?;
    end_sessions(&mut *db, user, None).await?;
    end_reset_links(db, user).await
}

/// The account's reset links stop working.
async fn end_reset_links(db: &mut PgConnection, user: Uuid) -> ApiResult<()> {
    sqlx::query(
        "UPDATE email_tokens SET used_at = now() WHERE user_id = $1 AND purpose = 'reset' AND used_at IS NULL",
    )
    .bind(user)
    .execute(db)
    .await?;
    Ok(())
}

// ---- The account ----------------------------------------------------------------------------

pub async fn update_profile(db: &PgPool, user: Uuid, nickname: &str, about: &str) -> ApiResult<()> {
    sqlx::query("UPDATE users SET nickname = $2, about = $3, updated_at = now() WHERE id = $1")
        .bind(user)
        .bind(nickname)
        .bind(about)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn update_privacy(db: &PgPool, user: Uuid, privacy: &Privacy) -> ApiResult<()> {
    sqlx::query(
        "UPDATE users SET show_about = $2, show_servers = $3, show_assets = $4, friend_requests = $5, messages = $6, \
         updated_at = now() WHERE id = $1",
    )
    .bind(user)
    .bind(&privacy.show_about)
    .bind(&privacy.show_servers)
    .bind(&privacy.show_assets)
    .bind(&privacy.friend_requests)
    .bind(&privacy.messages)
    .execute(db)
    .await?;
    Ok(())
}

/// Sets the picture's tag (None removes it); the tag it replaced.
pub async fn replace_avatar<'e>(
    db: impl PgExecutor<'e>,
    user: Uuid,
    tag: Option<&str>,
) -> ApiResult<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "WITH old AS (SELECT avatar FROM users WHERE id = $1 FOR UPDATE) \
         UPDATE users SET avatar = $2, updated_at = now() WHERE id = $1 RETURNING (SELECT avatar FROM old)",
    )
    .bind(user)
    .bind(tag)
    .fetch_optional(db)
    .await?
    .flatten())
}

pub async fn change_email(db: &PgPool, user: Uuid, email: &str) -> ApiResult<()> {
    sqlx::query(
        "UPDATE users SET email = $2, email_verified_at = NULL, updated_at = now() WHERE id = $1",
    )
    .bind(user)
    .bind(email)
    .execute(db)
    .await
    .map_err(taken)?;
    Ok(())
}

/// The new password of an account page; reset links asked for before it stop working.
pub async fn set_password(db: &mut PgConnection, user: Uuid, password_hash: &str) -> ApiResult<()> {
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(user)
        .bind(password_hash)
        .execute(&mut *db)
        .await?;
    end_reset_links(db, user).await
}

/// Ends the account's browser sessions but `keep`, and every launcher sign-in.
pub async fn end_sessions(db: &mut PgConnection, user: Uuid, keep: Option<Uuid>) -> ApiResult<()> {
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND ($2::uuid IS NULL OR id <> $2)")
        .bind(user)
        .bind(keep)
        .execute(&mut *db)
        .await?;
    sqlx::query("DELETE FROM oauth_grants WHERE user_id = $1")
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

pub async fn sessions(db: &PgPool, user: Uuid, current: Uuid) -> ApiResult<Vec<SessionInfo>> {
    Ok(sqlx::query_as::<_, SessionInfo>(
        "SELECT id, created_at, last_seen_at, host(ip) AS ip, user_agent, id = $2 AS current \
         FROM sessions WHERE user_id = $1 AND expires_at > now() ORDER BY last_seen_at DESC LIMIT 100",
    )
    .bind(user)
    .bind(current)
    .fetch_all(db)
    .await?)
}

/// Ends one session; the browser session's own id when it is the one signing out.
pub async fn end_session(db: &PgPool, id: Uuid, user: Uuid) -> ApiResult<bool> {
    let gone = sqlx::query("DELETE FROM sessions WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}

pub async fn launcher_signins(db: &PgPool, user: Uuid) -> ApiResult<Vec<LauncherSignIn>> {
    Ok(sqlx::query_as::<_, LauncherSignIn>(
        "SELECT id, device, created_at, last_seen_at FROM oauth_grants \
         WHERE user_id = $1 AND client_id = 'romevi-launcher' AND expires_at > now() ORDER BY last_seen_at DESC",
    )
    .bind(user)
    .fetch_all(db)
    .await?)
}

pub async fn end_launcher_signin(db: &PgPool, id: Uuid, user: Uuid) -> ApiResult<bool> {
    let gone = sqlx::query("DELETE FROM oauth_grants WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user)
        .execute(db)
        .await?
        .rows_affected();
    Ok(gone > 0)
}

/// The storage keys of every asset file the account owns.
pub async fn asset_files(db: &PgPool, owner: Uuid) -> ApiResult<Vec<String>> {
    Ok(sqlx::query_scalar(
        "SELECT v.storage_key FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.owner_id = $1",
    )
    .bind(owner)
    .fetch_all(db)
    .await?)
}

pub async fn delete_direct_conversations(db: &PgPool, ids: &[Uuid]) -> ApiResult<()> {
    sqlx::query("DELETE FROM conversations WHERE kind = 'direct' AND id = ANY($1)")
        .bind(ids)
        .execute(db)
        .await?;
    Ok(())
}

/// Deletes the account; everything it owns goes with it (the schema's cascades).
pub async fn delete_user(db: &PgPool, user: Uuid) -> ApiResult<()> {
    sqlx::query("DELETE FROM users WHERE id = $1")
        .bind(user)
        .execute(db)
        .await?;
    Ok(())
}

// ---- The name filters -----------------------------------------------------------------------

pub async fn user_count(db: &PgPool) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(db)
        .await
}

/// Every username and email, lower-cased.
pub fn all_names(db: &PgPool) -> impl Stream<Item = sqlx::Result<(String, Option<String>)>> + '_ {
    sqlx::query_as::<_, (String, Option<String>)>(
        "SELECT lower(username::text), lower(email::text) FROM users",
    )
    .fetch(db)
}

/// The tag of an enabled account's profile picture, if it has one.
pub async fn avatar_tag(db: &PgPool, user: Uuid) -> sqlx::Result<Option<String>> {
    let current: Option<Option<String>> =
        sqlx::query_scalar("SELECT avatar FROM users WHERE id = $1 AND disabled_at IS NULL")
            .bind(user)
            .fetch_optional(db)
            .await?;
    Ok(current.flatten())
}
