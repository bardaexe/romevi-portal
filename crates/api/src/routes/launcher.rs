//! The launcher's own endpoints. The launcher signs in through the portal's OAuth 2.0 server
//! (`routes::oauth`, client `romevi-launcher`, scope `launcher`) and calls these with its access
//! token as `Authorization: Bearer …`. They accept nothing else, and the browser API accepts no
//! access token, so a stolen one cannot change a password or delete an account.
//!
//! The account page lists and ends the launcher sign-ins (grants) with the browser session.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::header::HeaderMap;
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::Serialize;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::routes::oauth::{self, SCOPE_LAUNCHER};
use crate::session::{Auth, User};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/me", get(me))
        .route("/signins", get(signins))
        .route("/signins/{id}", delete(revoke))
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

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        load(&parts.headers, state).await?.map(LauncherAuth).ok_or(ApiError::Unauthorized)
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
}

impl From<&User> for LauncherUser {
    fn from(u: &User) -> Self {
        Self { id: u.id, username: u.username.clone(), nickname: u.nickname.clone(), roles: u.roles.clone(), trusted: u.trusted() }
    }
}

async fn me(LauncherAuth(user): LauncherAuth) -> Json<LauncherUser> {
    Json(LauncherUser::from(&user))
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

async fn revoke(State(state): State<AppState>, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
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
