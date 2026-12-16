// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Signed-in sessions. The browser holds a random token in an HttpOnly cookie; the database holds
//! its SHA-256. Signing out, a password change or an admin can end a session at once, which a
//! self-contained token (a JWT) could not do.

use axum::extract::FromRequestParts;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::http::request::Parts;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::{self, ClientIp};
use crate::state::AppState;

pub const COOKIE: &str = "__Host-romevi_session";

pub mod role {
    pub const DEVELOPER: &str = "developer";
    pub const SUPPORT: &str = "support";
    pub const ADMIN: &str = "admin";
    pub const ALL: [&str; 3] = [DEVELOPER, SUPPORT, ADMIN];
}

#[derive(Clone, Debug, Serialize, sqlx::FromRow)]
pub struct User {
    pub id: Uuid,
    pub username: String,
    pub email: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub email_verified_at: Option<OffsetDateTime>,
    pub nickname: String,
    pub roles: Vec<String>,
    pub plan_id: String,
    pub has_password: bool,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    /// The profile picture's tag ([`crate::avatar`]).
    #[serde(skip)]
    pub avatar: Option<String>,
    /// The profile picture's address on the portal (`/api/v1/public/avatars/<id>/<tag>`).
    pub avatar_url: Option<String>,
    /// A few lines about themselves, on their profile.
    pub about: String,
    #[sqlx(flatten)]
    pub privacy: Privacy,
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
        self.roles.iter().any(|r| r == role || r == role::ADMIN)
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

/// The user's columns, as `User` reads them (`u` is `users`).
pub const USER_COLUMNS: &str = "u.id, u.username::text AS username, u.email::text AS email, \
    u.email_verified_at, u.nickname, u.roles, u.plan_id, (u.password_hash IS NOT NULL) AS has_password, u.created_at, \
    u.avatar, CASE WHEN u.avatar IS NULL THEN NULL ELSE '/api/v1/public/avatars/' || u.id::text || '/' || u.avatar END AS avatar_url, \
    u.about, u.show_about, u.show_servers, u.show_assets, u.friend_requests, u.messages";

/// A signed-in user; rejects the request with 401 otherwise.
pub struct Auth(pub User);

/// The user when signed in.
pub struct MaybeAuth(pub Option<User>);

async fn load(parts: &Parts, state: &AppState) -> ApiResult<Option<User>> {
    let Some(token) = http::cookie(&parts.headers, COOKIE) else {
        return Ok(None);
    };
    if token.len() > 128 {
        return Ok(None);
    }
    let hash = crypto::sha256(token.as_bytes());
    let user = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, s.id AS session_id FROM sessions s JOIN users u ON u.id = s.user_id \
         WHERE s.token_hash = $1 AND s.expires_at > now() AND u.disabled_at IS NULL"
    ))
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    if let Some(user) = &user {
        // At most one write per session per five minutes.
        let db = state.db.clone();
        let id = user.session_id;
        tokio::spawn(async move {
            let _ = sqlx::query(
                "UPDATE sessions SET last_seen_at = now() WHERE id = $1 AND last_seen_at < now() - interval '5 minutes'",
            )
            .bind(id)
            .execute(&db)
            .await;
        });
    }
    Ok(user)
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        load(parts, state)
            .await?
            .map(Auth)
            .ok_or(ApiError::Unauthorized)
    }
}

impl FromRequestParts<AppState> for MaybeAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        Ok(MaybeAuth(load(parts, state).await?))
    }
}

/// Starts a session; the result is the `Set-Cookie` header to send.
pub async fn start(
    state: &AppState,
    user_id: Uuid,
    ip: ClientIp,
    headers: &HeaderMap,
) -> ApiResult<HeaderValue> {
    let (token, hash) = crypto::token("");
    let lifetime = state.config.session_lifetime;
    sqlx::query(
        "INSERT INTO sessions (id, token_hash, user_id, expires_at, ip, user_agent) \
         VALUES ($1, $2, $3, now() + make_interval(secs => $4), $5::inet, $6)",
    )
    .bind(Uuid::now_v7())
    .bind(&hash[..])
    .bind(user_id)
    .bind(lifetime.as_secs() as f64)
    .bind(ip.0.to_string())
    .bind(http::user_agent(headers))
    .execute(&state.db)
    .await?;
    Ok(http::set_cookie(COOKIE, &token, lifetime.as_secs()))
}

pub fn with_cookie(
    mut response: axum::response::Response,
    cookie: HeaderValue,
) -> axum::response::Response {
    response.headers_mut().append(header::SET_COOKIE, cookie);
    response
}

pub async fn audit(
    state: &AppState,
    user_id: Option<Uuid>,
    ip: Option<ClientIp>,
    action: &str,
    detail: serde_json::Value,
) {
    let result = sqlx::query(
        "INSERT INTO audit_log (user_id, ip, action, detail) VALUES ($1, $2::inet, $3, $4)",
    )
    .bind(user_id)
    .bind(ip.map(|i| i.0.to_string()))
    .bind(action)
    .bind(detail)
    .execute(&state.db)
    .await;
    if let Err(error) = result {
        tracing::error!(%error, action, "audit log write failed");
    }
}
