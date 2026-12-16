// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The public server list: what the launcher and the portal show players. No sign-in.
//! Also profile pictures, which anyone may see.
//!
//! A server is online for players only while its lease is live and the portal reached it from
//! the internet in the last three minutes (`crate::probe::LISTED`); one nobody can join is left
//! out of the list, and its page shows it offline.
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

use crate::platform::error::{ApiError, ApiResult};
use crate::probe::LISTED;
use crate::server_page::Kind;
use crate::state::AppState;

const FRESH_FOR: Duration = Duration::from_secs(5);

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/servers", get(list))
        .route("/servers/{id}", get(one))
        .route("/servers/{id}/page", get(page))
        .route("/servers/{id}/pictures/{kind}/{tag}", get(picture))
        .route("/stats", get(stats))
        .route("/avatars/{user}/{tag}", get(avatar))
}

#[derive(Clone, Serialize, sqlx::FromRow)]
pub struct Listing {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// The owner's nickname, and their id for their profile.
    pub owner: String,
    pub owner_id: Uuid,
    /// The country (ISO 3166-1 two-letter code), or empty.
    pub region: String,
    pub address: String,
    pub port: i32,
    pub players: i32,
    pub max_players: i32,
    pub game_mode: String,
    pub version: String,
    /// The server key (64 hex) players connect with; null for older servers.
    pub key: Option<String>,
    pub upvotes: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub online_since: OffsetDateTime,
    /// The icon's tag; sent as `icon_url`. The list carries no other picture.
    #[serde(skip)]
    pub icon: Option<String>,
    #[sqlx(skip)]
    pub icon_url: Option<String>,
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
            && at.elapsed() < FRESH_FOR
        {
            return Ok(list.clone());
        }
        let list: Arc<Vec<Listing>> = Arc::new(
            sqlx::query_as::<_, Listing>(&format!(
                "SELECT s.id, s.name AS name, s.description, s.tags, u.nickname AS owner, s.owner_id, s.region, host(l.address) AS address, \
                 l.port, l.players, l.max_players, l.game_mode, l.version, encode(l.transport_key, 'hex') AS key, s.upvotes, l.started_at AS online_since, s.pictures -> 'icon' ->> 'tag' AS icon \
                 FROM server_leases l JOIN servers s ON s.id = l.server_id JOIN users u ON u.id = s.owner_id \
                 WHERE {LISTED} AND s.listed AND u.disabled_at IS NULL \
                 ORDER BY l.players DESC, s.upvotes DESC, l.started_at LIMIT 5000",
            ))
            .fetch_all(&state.db)
            .await?
            .into_iter()
            .map(|s| Listing { icon_url: s.icon.as_deref().map(|tag| Kind::Icon.url(s.id, tag)), ..s })
            .collect(),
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
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=5"),
    );
    response
}

async fn list(State(state): State<AppState>, Query(q): Query<ListQuery>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let needle =
        q.q.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_lowercase);
    let tag = q.tag.as_deref().map(str::to_lowercase);
    let matching: Vec<Listing> = all
        .iter()
        .filter(|s| {
            needle.as_ref().is_none_or(|n| {
                s.name.to_lowercase().contains(n)
                    || s.description.to_lowercase().contains(n)
                    || s.owner.to_lowercase().contains(n)
            })
        })
        .filter(|s| tag.as_ref().is_none_or(|t| s.tags.iter().any(|x| x == t)))
        .cloned()
        .collect();
    let limit = q.limit.unwrap_or(100).clamp(1, 500);
    let start = q.offset.min(matching.len());
    let end = (start + limit).min(matching.len());
    Ok(cached(
        Json(Page {
            total: matching.len(),
            servers: &matching[start..end],
        })
        .into_response(),
    ))
}

async fn one(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let server = all.iter().find(|s| s.id == id).ok_or(ApiError::NotFound)?;
    Ok(cached(Json(server).into_response()))
}

/// A server's page: what its owner set in the portal, and how it is doing. Listed servers only,
/// online or not; online means players can reach it (as in the list).
#[derive(Serialize, sqlx::FromRow)]
struct ServerPage {
    id: Uuid,
    name: String,
    owner: String,
    owner_id: Uuid,
    description: String,
    tags: Vec<String>,
    region: String,
    details: serde_json::Value,
    upvotes: i32,
    online: bool,
    address: Option<String>,
    port: Option<i32>,
    players: Option<i32>,
    max_players: Option<i32>,
    version: Option<String>,
    /// The server key (64 hex) players connect with, while online; null for older servers.
    key: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    online_since: Option<OffsetDateTime>,
    /// The most players at once in the last 24 hours.
    peak_24h: i32,
    #[serde(skip)]
    pictures: serde_json::Value,
    #[sqlx(skip)]
    icon_url: Option<String>,
    #[sqlx(skip)]
    banner_url: Option<String>,
}

async fn page(State(state): State<AppState>, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let mut page = sqlx::query_as::<_, ServerPage>(&format!(
        "SELECT s.id, s.name AS name, u.nickname AS owner, s.owner_id, s.description, s.tags, s.region, \
         s.details, s.upvotes, s.pictures, coalesce({LISTED}, false) AS online, \
         CASE WHEN {LISTED} THEN host(l.address) END AS address, \
         CASE WHEN {LISTED} THEN l.port END AS port, \
         CASE WHEN {LISTED} THEN l.players END AS players, \
         CASE WHEN {LISTED} THEN l.max_players END AS max_players, \
         CASE WHEN {LISTED} THEN l.version END AS version, \
         CASE WHEN {LISTED} THEN encode(l.transport_key, 'hex') END AS key, \
         CASE WHEN {LISTED} THEN l.started_at END AS online_since, \
         coalesce((SELECT max(peak) FROM server_player_hours h WHERE h.server_id = s.id \
             AND h.hour > now() - interval '24 hours'), 0) AS peak_24h \
         FROM servers s JOIN users u ON u.id = s.owner_id LEFT JOIN server_leases l ON l.server_id = s.id \
         WHERE s.id = $1 AND s.listed AND u.disabled_at IS NULL",
    ))
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)?;
    let url = |kind: Kind| {
        page.pictures
            .get(kind.name())
            .and_then(|p| p.get("tag"))
            .and_then(|t| t.as_str())
            .map(|tag| kind.url(id, tag))
    };
    let (icon, banner) = (url(Kind::Icon), url(Kind::Banner));
    page.icon_url = icon;
    page.banner_url = banner;
    Ok(cached(Json(page).into_response()))
}

/// A server's picture. Its address changes with the picture, so it is cached for a year.
async fn picture(
    State(state): State<AppState>,
    Path((id, kind, tag)): Path<(Uuid, String, String)>,
) -> ApiResult<Response> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    if !crate::platform::picture::is_tag(&tag) {
        return Err(ApiError::NotFound);
    }
    let current: Option<Option<String>> = sqlx::query_scalar(
        "SELECT s.pictures -> $2 ->> 'tag' FROM servers s JOIN users u ON u.id = s.owner_id \
         WHERE s.id = $1 AND s.listed AND u.disabled_at IS NULL",
    )
    .bind(id)
    .bind(kind.name())
    .fetch_optional(&state.db)
    .await?;
    if current.flatten().as_deref() != Some(tag.as_str()) {
        return Err(ApiError::NotFound);
    }
    let bytes = state
        .storage
        .get(&kind.key(id, &tag))
        .await
        .map_err(|_| ApiError::NotFound)?;
    Ok(immutable_picture(kind.shape().content_type(), bytes))
}

/// A picture's answer: never sniffed as anything else, never run as a document. Public, so other
/// origins may show it: the ROME VI launcher's window shows server pictures and avatars from its
/// own origin, and `same-origin` (the API's default) made its webview refuse them.
fn immutable_picture(content_type: &'static str, bytes: bytes::Bytes) -> Response {
    (
        [
            (header::CONTENT_TYPE, HeaderValue::from_static(content_type)),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            ),
            (
                header::X_CONTENT_TYPE_OPTIONS,
                HeaderValue::from_static("nosniff"),
            ),
            (
                header::CONTENT_SECURITY_POLICY,
                HeaderValue::from_static("default-src 'none'; sandbox; frame-ancestors 'none'"),
            ),
            (
                header::HeaderName::from_static("cross-origin-resource-policy"),
                HeaderValue::from_static("cross-origin"),
            ),
        ],
        bytes,
    )
        .into_response()
}

#[derive(Serialize)]
struct Stats {
    servers: usize,
    players: i64,
}

async fn stats(State(state): State<AppState>) -> ApiResult<Response> {
    let all = state.server_list.get(&state).await?;
    let players = all.iter().map(|s| i64::from(s.players)).sum();
    Ok(cached(
        Json(Stats {
            servers: all.len(),
            players,
        })
        .into_response(),
    ))
}

/// A profile picture. Its address changes with the picture, so it is cached for a year.
async fn avatar(
    State(state): State<AppState>,
    Path((user, tag)): Path<(Uuid, String)>,
) -> ApiResult<Response> {
    if !crate::features::accounts::avatar::is_tag(&tag) {
        return Err(ApiError::NotFound);
    }
    let current: Option<Option<String>> =
        sqlx::query_scalar("SELECT avatar FROM users WHERE id = $1 AND disabled_at IS NULL")
            .bind(user)
            .fetch_optional(&state.db)
            .await?;
    if current.flatten().as_deref() != Some(tag.as_str()) {
        return Err(ApiError::NotFound);
    }
    let png = state
        .storage
        .get(&crate::features::accounts::avatar::key(user, &tag))
        .await
        .map_err(|_| ApiError::NotFound)?;
    Ok(immutable_picture("image/png", png))
}
