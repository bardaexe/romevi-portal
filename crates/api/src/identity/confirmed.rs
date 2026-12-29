// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Sessions confirmed by the password a short while ago. Dangerous actions need one, so a browser
//! left open, or a stolen cookie, is not enough for them. It belongs to one session and ends with
//! it: a new session is never confirmed.

use std::time::Duration;

use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

use crate::identity::User;
use crate::platform::error::{ApiError, ApiResult};

/// How long a session stays confirmed. Its use does not lengthen it.
const CONFIRMED_FOR: Duration = Duration::from_secs(15 * 60);

/// Confirms `user`'s session, and says until when. `proved` is the password's hash their password
/// was checked against; none when the password was changed since, or the session ended.
pub async fn confirm(
    db: &PgPool,
    user: &User,
    proved: &str,
) -> sqlx::Result<Option<OffsetDateTime>> {
    // The lock makes it wait for a password change under way, which clears what is confirmed.
    sqlx::query_scalar(
        "WITH proved AS (SELECT id FROM users WHERE id = $2 AND password_hash = $3 FOR SHARE) \
         UPDATE sessions s SET confirmed_until = now() + make_interval(secs => $4) FROM proved \
         WHERE s.id = $1 AND s.user_id = proved.id AND s.expires_at > now() RETURNING s.confirmed_until",
    )
    .bind(user.session_id)
    .bind(user.id)
    .bind(proved)
    .bind(CONFIRMED_FOR.as_secs_f64())
    .fetch_optional(db)
    .await
}

/// Refuses a session that was not confirmed lately, with a code of its own: the page asks for the
/// password and does the same again.
pub async fn require(db: &PgPool, user: &User) -> ApiResult<()> {
    if !user.has_password {
        return Err(no_password());
    }
    let confirmed: Option<bool> = sqlx::query_scalar(
        "SELECT coalesce(confirmed_until > now(), false) FROM sessions WHERE id = $1",
    )
    .bind(user.session_id)
    .fetch_optional(db)
    .await?;
    match confirmed {
        Some(true) => Ok(()),
        _ => Err(ApiError::refused(
            "confirmation_needed",
            "enter your password to go on",
        )),
    }
}

/// No session of `user` is confirmed any more.
pub async fn end(db: &mut PgConnection, user: &User) -> sqlx::Result<()> {
    sqlx::query("UPDATE sessions SET confirmed_until = NULL WHERE user_id = $1")
        .bind(user.id)
        .execute(db)
        .await?;
    Ok(())
}

/// An account without a password can prove nothing here. The emailed link sets one.
pub fn no_password() -> ApiError {
    ApiError::refused(
        "no_password",
        "your account has no password; set one with the link we can email you",
    )
}
