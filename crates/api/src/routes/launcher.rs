// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher's own endpoints. The launcher signs in through the portal's OAuth 2.0 server
//! (`routes::oauth`, client `romevi-launcher`, scope `launcher`) and calls these with its access
//! token as `Authorization: Bearer …`. They accept nothing else, and the browser API accepts no
//! access token, so a stolen one cannot change a password or delete an account.
//!
//! The account page lists and ends the launcher sign-ins (grants) with the browser session.
//!
//! `POST /join` gives the launcher a join ticket for one game server (`crate::signing`): the
//! server checks the portal's signature and signs the player in, and never sees a token that
//! works on the portal.
//!
//! With the server's portal id (`server`), it also starts the player's play session there: a
//! server may ask for the profile of a player whose session is on it (`routes::profiles`). The
//! answer then also carries that server's key (protocol 17), read from its live lease at that
//! moment, and so does the ticket (claim `key`): the launcher connects with it pinned, and the
//! server refuses a ticket made for another key.
//!
//! `GET` and `POST /profile-requests/{id}`: a server asks for the player's profile fields; the
//! launcher shows the prompt and sends the answer (`routes::profiles`).
//!
//! `POST /telemetry` gives the launcher a telemetry token for the game it starts
//! (`crate::routes::telemetry`).
//!
//! `POST /reports` sends a problem report the player read in the launcher (its log, with names
//! and folders removed there) to support, as a bug ticket they follow on the portal.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::StatusCode;
use axum::http::header::HeaderMap;
use axum::http::request::Parts;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::routes::oauth::{self, SCOPE_LAUNCHER};
use crate::session::{Auth, User};
use crate::signing::{TICKET_SECONDS, ticket_id};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me))
        .route("/signins", get(signins))
        .route("/signins/{id}", delete(revoke))
        .route("/join", post(join))
        .route("/reports", post(report))
        .nest("/friends", crate::routes::friends::routes())
        .merge(crate::routes::telemetry::launcher_routes())
        .merge(crate::routes::profiles::launcher_routes())
}

/// A launcher signed in for this user (an access token with the `launcher` scope); 401 otherwise.
/// `session_id` is the grant's id.
pub struct LauncherAuth(pub User);

/// The launcher's access token, if the request carries one.
pub fn bearer(headers: &HeaderMap) -> Option<&str> {
    oauth::bearer(headers)
}

pub async fn load(headers: &HeaderMap, state: &AppState) -> ApiResult<Option<User>> {
    oauth::user_for(headers, state, SCOPE_LAUNCHER).await
}

impl FromRequestParts<AppState> for LauncherAuth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        load(&parts.headers, state)
            .await?
            .map(LauncherAuth)
            .ok_or(ApiError::Unauthorized)
    }
}

#[derive(Serialize)]
pub struct LauncherUser {
    id: Uuid,
    username: String,
    nickname: String,
    roles: Vec<String>,
    /// A confirmed email: needed to share benchmark sessions.
    trusted: bool,
    /// The profile picture, on the portal (a path: put the portal's address before it).
    avatar_url: Option<String>,
}

impl From<&User> for LauncherUser {
    fn from(u: &User) -> Self {
        Self {
            id: u.id,
            username: u.username.clone(),
            nickname: u.nickname.clone(),
            roles: u.roles.clone(),
            trusted: u.trusted(),
            avatar_url: u.avatar_url.clone(),
        }
    }
}

async fn me(LauncherAuth(user): LauncherAuth) -> Json<LauncherUser> {
    Json(LauncherUser::from(&user))
}

#[derive(Deserialize)]
struct JoinRequest {
    /// The game server's sign-in key (64 hex), as the server publishes it.
    audience: String,
    /// The server's portal id, when the player chose a listed server: their play session there
    /// starts, so the server may ask for their profile (`routes::profiles`). Older launchers
    /// leave it out.
    #[serde(default)]
    server: Option<Uuid>,
}

#[derive(Serialize)]
struct JoinTicket {
    ticket: String,
    expires_in: i64,
    /// With `server`: the server key (64 hex) of that server's live lease, listed or not, read
    /// now; the launcher and the game connect with it pinned. Null without `server`, while the
    /// server is not running, and for older servers.
    key: Option<String>,
}

/// The key of a server's live lease, if it runs and reported one.
async fn server_key(state: &AppState, server: Uuid) -> ApiResult<Option<String>> {
    Ok(sqlx::query_scalar::<_, Option<String>>(
        "SELECT encode(transport_key, 'hex') FROM server_leases WHERE server_id = $1 AND expires_at > now()",
    )
    .bind(server)
    .fetch_optional(&state.db)
    .await?
    .flatten())
}

/// A join ticket for the game server with sign-in key `audience`.
async fn join(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<JoinRequest>,
) -> ApiResult<Json<JoinTicket>> {
    check(&state.limits.oauth, &ip.0)?;
    let audience = body.audience.trim().to_ascii_lowercase();
    if audience.len() != 64 || !audience.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(ApiError::bad(
            "audience",
            "audience must be the server's 64-character sign-in key",
        ));
    }
    let mut key = None;
    if let Some(server) = body.server {
        crate::routes::profiles::joined(&state, user.id, server).await?;
        key = server_key(&state, server).await?;
    }
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let mut claims = json!({
        "iss": state.config.link(""),
        "aud": audience,
        "sub": user.id,
        "name": user.username,
        "nickname": user.nickname,
        "roles": user.roles,
        "trusted": user.trusted(),
        "iat": now,
        "exp": now + TICKET_SECONDS,
        "jti": ticket_id(),
    });
    // The server refuses a ticket whose `key` is not its own.
    if let Some(key) = &key {
        claims["key"] = json!(key);
    }
    let ticket = state.signer.sign(&claims);
    Ok(Json(JoinTicket {
        ticket,
        expires_in: TICKET_SECONDS,
        key,
    }))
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
            "SELECT id, device, created_at, last_seen_at FROM oauth_grants \
             WHERE user_id = $1 AND client_id = 'romevi-launcher' AND expires_at > now() ORDER BY last_seen_at DESC",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn revoke(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let gone = sqlx::query("DELETE FROM oauth_grants WHERE id = $1 AND user_id = $2")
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

#[derive(Deserialize)]
struct ProblemReport {
    subject: String,
    body: String,
}

#[derive(Serialize)]
struct ReportSent {
    id: Uuid,
    number: i64,
    /// The ticket's page on the portal, where staff answer.
    url: String,
}

/// A problem report from the launcher: a bug ticket in the player's name.
async fn report(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    Json(body): Json<ProblemReport>,
) -> ApiResult<(StatusCode, Json<ReportSent>)> {
    let id = crate::routes::support::open_ticket(&state, &user, &body.subject, "bug", &body.body)
        .await?;
    let number: i64 = sqlx::query_scalar("SELECT number FROM tickets WHERE id = $1")
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    let url = state.config.link(&format!("/support/{id}"));
    Ok((StatusCode::CREATED, Json(ReportSent { id, number, url })))
}
