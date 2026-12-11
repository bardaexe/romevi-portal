//! The public server list: what the launcher and the portal show players. No sign-in.
//! Also profile pictures, which anyone may see.
//!
//! Every instance rebuilds the list from the database at most every few seconds and answers
//! everyone from that copy, so a crowd of launchers costs one query per instance per interval.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

const FRESH_FOR: Duration = Duration::from_secs(5);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/servers", get(list))
        .route("/servers/{id}", get(one))
        .route("/stats", get(stats))
        .route("/avatars/{user}/{tag}", get(avatar))
}

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Listing {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub owner: String,
    pub address: String,
    pub port: i32,
    pub players: i32,
    pub max_players: i32,
    pub game_mode: String,
    pub version: String,
    pub upvotes: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub online_since: OffsetDateTime,
}

#[derive(Default)]
pub struct ListCache {
    snapshot: Mutex<Option<(Instant, Arc<Vec<Listing>>)>>,
}

impl ListCache {
    pub async fn get(&self, state: &AppState) -> ApiResult<Arc<Vec<Listing>>> {
        // Holding the lock through the query: concurrent requests wait for one rebuild
        // instead of each running their own.
        let mut slot = self.snapshot.lock().await;
        if let Some((at, list)) = slot.as_ref()
            && at.elapsed() < FRESH_FOR {
                return Ok(list.clone());
            }
        let list = Arc::new(
            sqlx::query_as::<_, Listing>(
                "SELECT s.id, s.name, s.description, s.tags, u.nickname AS owner, host(l.address) AS address, \
                 l.port, l.players, l.max_players, l.game_mode, l.version, s.upvotes, l.started_at AS online_since \
                 FROM server_leases l JOIN servers s ON s.id = l.server_id JOIN users u ON u.id = s.owner_id \
                 WHERE l.expires_at > now() AND s.listed AND u.disabled_at IS NULL \
                 ORDER BY l.players DESC, s.upvotes DESC, l.started_at LIMIT 5000",
            )
            .fetch_all(&state.db)
            .await?,
        );
        *slot = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// Drops the copy so the next request sees an owner's change at once (on this instance).
    pub async fn invalidate(&self) {
        *self.snapshot.lock().await = None;
    }
}

#[derive(Deserialize)]
struct ListQuery {
    q: Option<String>,
    tag: Option<String>,
    #[serde(default)]
    offset: usize,
    limit: Option<usize>,
}

#[derive(Serialize)]
struct Page<'a> {
    total: usize,
    servers: &'a [Listing],
}

fn cached(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=5"));
    response
}

async fn list(State(state): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let needle = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_lowercase);
    let tag = q.tag.as_deref().map(str::to_lowercase);
    let matching: Vec<Listing> = all
        .iter()
        .filter(|s| {
            needle.as_ref().is_none_or(|n| {
                s.name.to_lowercase().contains(n) || s.description.to_lowercase().contains(n) || s.owner.to_lowercase().contains(n)
            })
        })
        .filter(|s| tag.as_ref().is_none_or(|t| s.tags.iter().any(|x| x == t)))
        .cloned()
        .collect();
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let start = q.offset.min(matching.len());
    let end = (start + limit).min(matching.len());
    Ok(cached(Json(Page { total: matching.len(), servers: &matching[start..end] }).into_response()))
}

async fn one(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let server = all.iter().find(|s| s.id == id).ok_or(ApiError::NotFound)?;
    Ok(cached(Json(server).into_response()))
}

#[derive(Serialize)]
struct Stats {
    servers: usize,
    players: i64,
}

async fn stats(State(state): State<AppState>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let players = all.iter().map(|s| i64::from(s.players)).sum();
    Ok(cached(Json(Stats { servers: all.len(), players }).into_response()))
}

/// A profile picture. Its address changes with the picture, so it is cached for a year.
async fn avatar(State(state): State<AppState>, Path((user, tag)): Path<(Uuid, String)>) -> ApiResult<Response> {
    if !crate::avatar::is_tag(&tag) {
        return Err(ApiError::NotFound);
    }
    let current: Option<Option<String>> = sqlx::query_scalar("SELECT avatar FROM users WHERE id = $1 AND disabled_at IS NULL")
        .bind(user)
        .fetch_optional(&state.db)
        .await?;
    if current.flatten().as_deref() != Some(tag.as_str()) {
        return Err(ApiError::NotFound);
    }
    let png = state.storage.get(&crate::avatar::key(user, &tag)).await.map_err(|_| ApiError::NotFound)?;
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("image/png")),
            (header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable")),
            (header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff")),
            (header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'none'; sandbox")),
        ],
        png,
    )
        .into_response())
}
