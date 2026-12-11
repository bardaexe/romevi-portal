//! Signing the launcher in: OAuth 2.0 for native apps (RFC 8252) with PKCE (RFC 7636, S256).
//!
//! 1. The launcher makes a random verifier, listens on `http://127.0.0.1:<port>/callback` and
//!    opens the portal's `/launcher/authorize?challenge=…&redirect=…&state=…` page in the
//!    player's browser.
//! 2. The player signs in there however they like (password, Google, Discord, Steam) and
//!    approves. The page calls `POST /authorize` with the browser session; the answer is the
//!    loopback address with a one-time code and the launcher's `state`.
//! 3. The launcher calls `POST /token` with the code and the verifier and gets its own token.
//!
//! A code is useless without the verifier, which never leaves the launcher, and is only ever
//! sent to a loopback address. The launcher's token is sent as `Authorization: Bearer …` and is
//! accepted only by the launcher's endpoints ([`LauncherAuth`]), never by the browser API.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::header::{self, HeaderMap};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::json;
use subtle::ConstantTimeEq;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::session::{self, Auth, User, USER_COLUMNS};
use crate::state::AppState;

/// Launcher tokens start with this, so a leaked one is recognisable (and scannable).
pub const TOKEN_PREFIX: &str = "romevi_lt_";
/// A sign-in lapses after this long without use.
const IDLE_DAYS: i64 = 90;
/// How long the one-time code is good for.
const CODE_SECONDS: i64 = 300;
/// The most launcher sign-ins one account keeps; the oldest goes first.
const MAX_SIGNINS: i64 = 20;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/authorize", post(authorize))
        .route("/token", post(token))
        .route("/me", get(me))
        .route("/logout", post(logout))
        .route("/signins", get(signins))
        .route("/signins/{id}", delete(revoke))
}

/// A launcher signed in for this user; 401 otherwise.
pub struct LauncherAuth(pub User);

/// The launcher's bearer token, if the request carries one.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .filter(|t| t.starts_with(TOKEN_PREFIX) && t.len() <= 128)
}

pub async fn load(headers: &HeaderMap, state: &AppState) -> ApiResult<Option<User>> {
    let Some(token) = bearer(headers) else { return Ok(None) };
    let hash = crypto::sha256(token.as_bytes());
    let user = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, t.id AS session_id FROM launcher_tokens t JOIN users u ON u.id = t.user_id \
         WHERE t.token_hash = $1 AND t.expires_at > now() AND u.disabled_at IS NULL"
    ))
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    if let Some(user) = &user {
        // Use keeps a sign-in alive; at most one write per hour.
        let db = state.db.clone();
        let id = user.session_id;
        tokio::spawn(async move {
            let _ = sqlx::query(
                "UPDATE launcher_tokens SET last_seen_at = now(), expires_at = now() + make_interval(days => $2) \
                 WHERE id = $1 AND last_seen_at < now() - interval '1 hour'",
            )
            .bind(id)
            .bind(IDLE_DAYS as i32)
            .execute(&db)
            .await;
        });
    }
    Ok(user)
}

impl FromRequestParts<AppState> for LauncherAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        load(&parts.headers, state).await?.map(LauncherAuth).ok_or(ApiError::Unauthorized)
    }
}

/// The loopback address a code may be sent to: `http://127.0.0.1:<port>/callback` or the IPv6
/// form, on a port a program may listen on without privileges.
fn loopback(redirect: &str) -> bool {
    let Ok(url) = url::Url::parse(redirect) else { return false };
    let host_ok = matches!(url.host_str(), Some("127.0.0.1") | Some("[::1]"));
    url.scheme() == "http"
        && host_ok
        && url.port().is_some_and(|p| p >= 1024)
        && url.path() == "/callback"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

fn url_safe(text: &str, min: usize, max: usize, extra: &[u8]) -> bool {
    (min..=max).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || extra.contains(&b))
}

#[derive(Deserialize)]
struct AuthorizeBody {
    challenge: String,
    redirect: String,
    state: String,
}

#[derive(Serialize)]
struct Authorized {
    /// Where the page sends the browser: the launcher's loopback address with the code.
    redirect: String,
}

async fn authorize(
    State(state): State<AppState>,
    Auth(user): Auth,
    ip: ClientIp,
    Json(body): Json<AuthorizeBody>,
) -> ApiResult<Json<Authorized>> {
    check(&state.limits.auth, &ip.0)?;
    if !url_safe(&body.challenge, 43, 43, &[]) {
        return Err(ApiError::bad("invalid_challenge", "the launcher's sign-in request is not valid"));
    }
    if !loopback(&body.redirect) || body.redirect.len() > 64 {
        return Err(ApiError::bad("invalid_redirect", "a launcher can only be signed in on this computer"));
    }
    if !url_safe(&body.state, 16, 128, &[]) {
        return Err(ApiError::bad("invalid_state", "the launcher's sign-in request is not valid"));
    }
    let (code, hash) = crypto::token("");
    sqlx::query(
        "INSERT INTO launcher_codes (code_hash, user_id, challenge, redirect, expires_at) \
         VALUES ($1, $2, $3, $4, now() + make_interval(secs => $5))",
    )
    .bind(&hash[..])
    .bind(user.id)
    .bind(&body.challenge)
    .bind(&body.redirect)
    .bind(CODE_SECONDS as f64)
    .execute(&state.db)
    .await?;
    let mut url = url::Url::parse(&body.redirect).map_err(|e| ApiError::Internal(e.into()))?;
    url.query_pairs_mut().append_pair("code", &code).append_pair("state", &body.state);
    Ok(Json(Authorized { redirect: url.into() }))
}

#[derive(Deserialize)]
struct TokenBody {
    code: String,
    verifier: String,
    redirect: String,
    /// What the launcher calls this computer in the account's list ("Windows PC").
    device: Option<String>,
}

#[derive(Serialize)]
pub struct LauncherUser {
    id: Uuid,
    username: String,
    nickname: String,
    roles: Vec<String>,
    /// Confirmed email or a linked provider: needed to share benchmark sessions.
    trusted: bool,
}

impl From<&User> for LauncherUser {
    fn from(u: &User) -> Self {
        Self { id: u.id, username: u.username.clone(), nickname: u.nickname.clone(), roles: u.roles.clone(), trusted: u.trusted() }
    }
}

#[derive(Serialize)]
struct Issued {
    token: String,
    #[serde(with = "time::serde::rfc3339")]
    expires_at: OffsetDateTime,
    user: LauncherUser,
}

async fn token(State(state): State<AppState>, ip: ClientIp, Json(body): Json<TokenBody>) -> ApiResult<Json<Issued>> {
    check(&state.limits.auth, &ip.0)?;
    let refused = || ApiError::denied("invalid_grant", "this sign-in has expired; sign in again from the launcher");
    if body.code.len() > 128 || !url_safe(&body.verifier, 43, 128, b".~") {
        return Err(refused());
    }
    let hash = crypto::sha256(body.code.as_bytes());
    // Taken in one statement, so a code works once even when two requests race.
    let row: Option<(Uuid, String, String)> = sqlx::query_as(
        "DELETE FROM launcher_codes WHERE code_hash = $1 AND expires_at > now() RETURNING user_id, challenge, redirect",
    )
    .bind(&hash[..])
    .fetch_optional(&state.db)
    .await?;
    let (user_id, challenge, redirect) = row.ok_or_else(refused)?;
    let expected = URL_SAFE_NO_PAD.encode(crypto::sha256(body.verifier.as_bytes()));
    if !bool::from(expected.as_bytes().ct_eq(challenge.as_bytes())) || redirect != body.redirect {
        return Err(refused());
    }
    let user = sqlx::query_as::<_, User>(&format!(
        "SELECT {USER_COLUMNS}, u.id AS session_id FROM users u WHERE u.id = $1 AND u.disabled_at IS NULL"
    ))
    .bind(user_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(refused)?;
    let device: Option<String> = body
        .device
        .map(|d| d.chars().filter(|c| !c.is_control()).take(64).collect::<String>())
        .filter(|d| !d.trim().is_empty());
    let (token, token_hash) = crypto::token(TOKEN_PREFIX);
    let mut tx = state.db.begin().await?;
    let expires_at: OffsetDateTime = sqlx::query_scalar(
        "INSERT INTO launcher_tokens (id, token_hash, user_id, device, expires_at) \
         VALUES ($1, $2, $3, $4, now() + make_interval(days => $5)) RETURNING expires_at",
    )
    .bind(Uuid::now_v7())
    .bind(&token_hash[..])
    .bind(user.id)
    .bind(&device)
    .bind(IDLE_DAYS as i32)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM launcher_tokens WHERE id IN (SELECT id FROM launcher_tokens WHERE user_id = $1 \
         ORDER BY last_seen_at DESC OFFSET $2)",
    )
    .bind(user.id)
    .bind(MAX_SIGNINS)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    session::audit(&state, Some(user.id), Some(ip), "launcher.signed_in", json!({ "device": device })).await;
    Ok(Json(Issued { token, expires_at, user: LauncherUser::from(&user) }))
}

async fn me(LauncherAuth(user): LauncherAuth) -> Json<LauncherUser> {
    Json(LauncherUser::from(&user))
}

async fn logout(State(state): State<AppState>, LauncherAuth(user): LauncherAuth) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM launcher_tokens WHERE id = $1").bind(user.session_id).execute(&state.db).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Serialize, sqlx::FromRow)]
struct SignIn {
    id: Uuid,
    device: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    last_seen_at: OffsetDateTime,
}

/// The launchers signed in to the account, for the account page.
async fn signins(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<SignIn>>> {
    Ok(Json(
        sqlx::query_as::<_, SignIn>(
            "SELECT id, device, created_at, last_seen_at FROM launcher_tokens \
             WHERE user_id = $1 AND expires_at > now() ORDER BY last_seen_at DESC",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn revoke(State(state): State<AppState>, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    let gone = sqlx::query("DELETE FROM launcher_tokens WHERE id = $1 AND user_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_loopback_callbacks_are_taken() {
        assert!(super::loopback("http://127.0.0.1:53682/callback"));
        assert!(super::loopback("http://[::1]:53682/callback"));
        for bad in [
            "https://127.0.0.1:53682/callback",
            "http://localhost:53682/callback",
            "http://127.0.0.1/callback",
            "http://127.0.0.1:80/callback",
            "http://127.0.0.1:53682/other",
            "http://127.0.0.1:53682/callback?x=1",
            "http://evil.example:53682/callback",
            "http://user@127.0.0.1:53682/callback",
        ] {
            assert!(!super::loopback(bad), "{bad}");
        }
    }
}
