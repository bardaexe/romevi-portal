// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A portal account as every part of the API sees it: who they are, their roles, their privacy
//! choices, and where their profile picture is.

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use super::terms::terms_version;
use crate::platform::error::{ApiError, ApiResult};

pub mod role {
    pub const DEVELOPER: &str = "developer";
    pub const SUPPORT: &str = "support";
    pub const ADMIN: &str = "admin";
    pub const ALL: [&str; 3] = [DEVELOPER, SUPPORT, ADMIN];
}

/// Where profile pictures are served (`/api/v1/public/avatars/<user>/<tag>`), as a literal for
/// `concat!`: the one place that names the path.
macro_rules! avatars_path {
    () => {
        "/api/v1/public/avatars/"
    };
}

/// The picture's address built in SQL from a `users` row named `u`, as a literal for `concat!`.
macro_rules! avatar_url_sql {
    () => {
        concat!(
            "CASE WHEN u.avatar IS NULL THEN NULL ELSE '",
            avatars_path!(),
            "' || u.id::text || '/' || u.avatar END"
        )
    };
}

/// Where profile pictures are served: a path on the portal, the start of every `avatar_url`.
pub const AVATARS_PATH: &str = avatars_path!();

/// A profile picture's address on the portal.
pub fn avatar_path(user: Uuid, tag: &str) -> String {
    format!("{AVATARS_PATH}{user}/{tag}")
}

/// The same address built in SQL from a `users` row named `u`, or NULL without a picture.
pub const AVATAR_URL_SQL: &str = avatar_url_sql!();

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub email_verified_at: Option<OffsetDateTime>,
    pub nickname: String,
    pub roles: Vec<String>,
    pub has_password: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// The profile picture's tag.
    #[serde(skip)]
    pub avatar: Option<String>,
    /// The profile picture's address on the portal ([`avatar_path`]).
    pub avatar_url: Option<String>,
    /// A few lines about themselves, on their profile.
    pub about: String,
    #[sqlx(flatten)]
    pub privacy: Privacy,
    /// They have not agreed to the terms in force yet ([`super::terms`]).
    pub terms_due: bool,
    /// The browser session's id, or the launcher grant's; nil when loaded otherwise.
    #[serde(skip)]
    pub session_id: Uuid,
}

/// Who sees what on someone's profile, and who may reach them.
#[derive(Clone, Debug, Serialize, Deserialize, sqlx::FromRow)]
pub struct Privacy {
    /// `everyone`, `friends` or `nobody`.
    pub show_about: String,
    pub show_servers: String,
    pub show_assets: String,
    /// `everyone` or `nobody`.
    pub friend_requests: String,
    /// `friends` or `nobody`.
    pub messages: String,
}

impl User {
    pub fn has_role(&self, role: &str) -> bool {
        self.roles
            .iter()
            .any(|held| held == role || held == role::ADMIN)
    }

    /// Proved they own something: a confirmed email. Needed for anything that costs us
    /// resources (servers, assets, benchmark sessions).
    pub fn trusted(&self) -> bool {
        self.email_verified_at.is_some()
    }

    pub fn require_trusted(&self) -> ApiResult<()> {
        if self.trusted() {
            Ok(())
        } else {
            Err(ApiError::Forbidden("confirm your email first"))
        }
    }

    pub fn require_role(&self, role: &str) -> ApiResult<()> {
        if self.has_role(role) {
            Ok(())
        } else {
            Err(ApiError::Forbidden(
                "your account does not have access to this",
            ))
        }
    }
}

/// The user's columns, as `User` reads them (`u` is `users`); the query adds `session_id`.
pub const USER_COLUMNS: &str = concat!(
    "u.id, u.username::text AS username, u.email::text AS email, u.email_verified_at, u.nickname, \
     u.roles, (u.password_hash IS NOT NULL) AS has_password, u.created_at, u.avatar, ",
    avatar_url_sql!(),
    " AS avatar_url, u.about, u.show_about, u.show_servers, u.show_assets, u.friend_requests, u.messages, \
     NOT EXISTS (SELECT 1 FROM terms_acceptances t WHERE t.user_id = u.id AND t.version = ",
    terms_version!(),
    ") AS terms_due"
);

/// A user by id, as an account (no session), enabled or not.
pub async fn by_id(db: &sqlx::PgPool, id: Uuid) -> ApiResult<User> {
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, '00000000-0000-0000-0000-000000000000'::uuid AS session_id FROM users u WHERE u.id = $1"
    ))
    .bind(id)
    .fetch_one(db)
    .await?)
}

/// An enabled user by id, as an account (`session_id` is their id).
pub async fn enabled(db: &sqlx::PgPool, id: Uuid) -> ApiResult<Option<User>> {
    Ok(sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, u.id AS session_id FROM users u WHERE u.id = $1 AND u.disabled_at IS NULL"
    ))
    .bind(id)
    .fetch_optional(db)
    .await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_avatar_address_is_the_same_in_rust_and_sql() {
        let id = Uuid::nil();
        assert_eq!(
            avatar_path(id, "0123456789abcdef"),
            "/api/v1/public/avatars/00000000-0000-0000-0000-000000000000/0123456789abcdef"
        );
        assert_eq!(
            AVATAR_URL_SQL,
            "CASE WHEN u.avatar IS NULL THEN NULL ELSE '/api/v1/public/avatars/' || u.id::text || '/' || u.avatar END"
        );
        assert!(USER_COLUMNS.contains(&format!("{AVATAR_URL_SQL} AS avatar_url")));
    }
}
