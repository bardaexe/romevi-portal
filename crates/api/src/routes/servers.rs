// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The signed-in user's game servers and their license keys.
//!
//! Here the owner sets everything players see of a server: its name in the list, description,
//! tags, country, extra details, logo and banner (`server_page`), and whether it is listed.
//! Pictures are drawn again at fixed sizes; nothing else of the uploaded file is kept.
//!
//! A license key (`romevi_sk_…`) is what a ROME VI server runs with. It is shown once, when made
//! or rotated; the portal keeps only its SHA-256 and the first characters to recognise it by.

use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identity::license::LICENSE_PREFIX;
use crate::identity::{Auth, audit};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::picture;
use crate::platform::validate;
use crate::routes::plans::{plan_for_update, within};
use crate::server_page::{self, Detail, Kind};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).delete(remove))
        .route("/{id}/license", post(rotate))
        .route(
            "/{id}/pictures/{kind}",
            post(set_picture)
                .delete(remove_picture)
                .layer(DefaultBodyLimit::max(picture::MAX_BYTES + 64 * 1024)),
        )
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Server {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    /// A country's ISO 3166-1 two-letter code, or empty.
    pub region: String,
    pub details: serde_json::Value,
    #[serde(skip)]
    pub icon: Option<String>,
    #[serde(skip)]
    pub banner: Option<String>,
    /// Where the website loads the logo and banner from.
    #[sqlx(default)]
    pub icon_url: Option<String>,
    #[sqlx(default)]
    pub banner_url: Option<String>,
    pub listed: bool,
    pub license_prefix: String,
    #[serde(with = "time::serde::rfc3339")]
    pub license_rotated_at: OffsetDateTime,
    pub upvotes: i32,
    #[serde(with = "time::serde::rfc3339")]
    pub created_at: OffsetDateTime,
    pub online: bool,
    pub address: Option<String>,
    pub port: Option<i32>,
    pub players: Option<i32>,
    pub max_players: Option<i32>,
    pub hostname: Option<String>,
    pub game_mode: Option<String>,
    pub version: Option<String>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub started_at: Option<OffsetDateTime>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub heartbeat_at: Option<OffsetDateTime>,
    /// Online and reached by the portal from the internet in the last three minutes: in the
    /// public list (if listed). False while offline.
    pub reachable: bool,
    /// The portal's last successful probe of the running server (null while offline).
    #[serde(with = "time::serde::rfc3339::option")]
    pub reachable_at: Option<OffsetDateTime>,
    /// Why the last probe failed (`timed out`, `no answer on UDP`, `identity mismatch`,
    /// `refused`, `not a ROME VI server`, `private address`, ...), or null.
    pub probe_error: Option<String>,
    /// The running server's key (64 hex), as it reported it; null while offline and for older
    /// servers.
    pub key: Option<String>,
}

const SELECT: &str = "SELECT s.id, s.name, s.description, s.tags, s.region, s.details, \
    s.pictures -> 'icon' ->> 'tag' AS icon, s.pictures -> 'banner' ->> 'tag' AS banner, s.listed, s.license_prefix, s.license_rotated_at, \
    s.upvotes, s.created_at, coalesce(l.expires_at > now(), false) AS online, host(l.address) AS address, l.port, \
    l.players, l.max_players, l.hostname, l.game_mode, l.version, l.started_at, l.heartbeat_at, \
    coalesce(l.expires_at > now() AND l.reachable_at > now() - interval '3 minutes', false) AS reachable, \
    CASE WHEN l.expires_at > now() THEN l.reachable_at END AS reachable_at, \
    CASE WHEN l.expires_at > now() THEN l.probe_error END AS probe_error, \
    CASE WHEN l.expires_at > now() THEN encode(l.transport_key, 'hex') END AS key \
    FROM servers s LEFT JOIN server_leases l ON l.server_id = s.id";

impl Server {
    fn with_urls(mut self) -> Self {
        self.icon_url = self.icon.as_deref().map(|tag| Kind::Icon.url(self.id, tag));
        self.banner_url = self
            .banner
            .as_deref()
            .map(|tag| Kind::Banner.url(self.id, tag));
        self
    }
}

async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Server>>> {
    let servers = sqlx::query_as::<_, Server>(&format!(
        "{SELECT} WHERE s.owner_id = $1 ORDER BY s.created_at"
    ))
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(servers.into_iter().map(Server::with_urls).collect()))
}

async fn fetch(state: &AppState, owner: Uuid, id: Uuid) -> ApiResult<Server> {
    sqlx::query_as::<_, Server>(&format!("{SELECT} WHERE s.id = $1 AND s.owner_id = $2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(&state.db)
        .await?
        .map(Server::with_urls)
        .ok_or(ApiError::NotFound)
}

async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Server>> {
    Ok(Json(fetch(&state, user.id, id).await?))
}

#[derive(Deserialize)]
struct NewServer {
    name: String,
    #[serde(default = "yes")]
    listed: bool,
}

fn yes() -> bool {
    true
}

#[derive(Serialize)]
struct WithLicense {
    server: Server,
    /// Shown once: the portal cannot show it again.
    license_key: String,
}

fn new_license() -> (String, [u8; 32], String) {
    let (key, hash) = crypto::token(LICENSE_PREFIX);
    let prefix = format!("{}…", &key[..LICENSE_PREFIX.len() + 6]);
    (key, hash, prefix)
}

async fn create(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<NewServer>,
) -> ApiResult<(StatusCode, Json<WithLicense>)> {
    user.require_trusted()?;
    let name = validate::shown(&body.name, "invalid_name", 1, 64)?;
    let mut tx = state.db.begin().await?;
    let plan = plan_for_update(&mut tx, user.id).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM servers WHERE owner_id = $1")
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    within(plan.max_servers, count, "servers")?;
    let (key, hash, prefix) = new_license();
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO servers (id, owner_id, name, listed, license_hash, license_prefix) VALUES ($1, $2, $3, $4, $5, $6)",
    )
    .bind(id)
    .bind(user.id)
    .bind(&name)
    .bind(body.listed)
    .bind(&hash[..])
    .bind(&prefix)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "server.created",
        json!({ "server_id": id }),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(WithLicense {
            server: fetch(&state, user.id, id).await?,
            license_key: key,
        }),
    ))
}

#[derive(Deserialize)]
struct ServerPatch {
    name: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    region: Option<String>,
    details: Option<Vec<Detail>>,
    listed: Option<bool>,
}

async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<ServerPatch>,
) -> ApiResult<Json<Server>> {
    let name = body
        .name
        .as_deref()
        .map(|n| validate::shown(n, "invalid_name", 1, 64))
        .transpose()?;
    let description = body
        .description
        .as_deref()
        .map(|d| validate::shown(d, "invalid_description", 0, 500))
        .transpose()?;
    let tags = body.tags.as_deref().map(validate::tags).transpose()?;
    let region = body
        .region
        .as_deref()
        .map(server_page::region)
        .transpose()?;
    let details = match body
        .details
        .as_deref()
        .map(server_page::details)
        .transpose()?
    {
        Some(details) => Some(serde_json::to_value(details).map_err(anyhow::Error::from)?),
        None => None,
    };
    let changed = sqlx::query(
        "UPDATE servers SET name = coalesce($3, name), description = coalesce($4, description), \
         tags = coalesce($5, tags), region = coalesce($6, region), details = coalesce($7, details), \
         listed = coalesce($8, listed), updated_at = now() WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .bind(name)
    .bind(description)
    .bind(tags)
    .bind(region)
    .bind(details)
    .bind(body.listed)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    state.server_list.invalidate().await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

async fn remove(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let gone = sqlx::query("DELETE FROM servers WHERE id = $1 AND owner_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    state.server_list.invalidate().await;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "server.deleted",
        json!({ "server_id": id }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// A new key; the old one stops working at once, and a server running on it loses its lease.
async fn rotate(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<WithLicense>> {
    let (key, hash, prefix) = new_license();
    let mut tx = state.db.begin().await?;
    let changed = sqlx::query(
        "UPDATE servers SET license_hash = $3, license_prefix = $4, license_rotated_at = now(), updated_at = now() \
         WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .bind(&hash[..])
    .bind(&prefix)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    state.server_list.invalidate().await;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "server.license_rotated",
        json!({ "server_id": id }),
    )
    .await;
    Ok(Json(WithLicense {
        server: fetch(&state, user.id, id).await?,
        license_key: key,
    }))
}

/// The server's logo or banner: multipart `file` (PNG, JPEG, WebP or GIF, at most 4 MB), cropped
/// from its centre and drawn again at the kind's size. Needs a confirmed email.
async fn set_picture(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, kind)): Path<(Uuid, String)>,
    mut form: Multipart,
) -> ApiResult<Json<Server>> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    fetch(&state, user.id, id).await?;
    let mut file = None;
    while let Some(field) = form
        .next_field()
        .await
        .map_err(|_| ApiError::bad("invalid_upload", "the upload was cut off; try again"))?
    {
        if field.name() == Some("file") {
            let bytes = field.bytes().await.map_err(|e| match e.status() {
                StatusCode::PAYLOAD_TOO_LARGE => ApiError::TooLarge,
                _ => ApiError::bad("invalid_upload", "the upload was cut off; try again"),
            })?;
            file = Some(bytes);
        }
    }
    let bytes = file.ok_or_else(|| ApiError::bad("invalid_upload", "choose a picture"))?;
    if bytes.is_empty() || bytes.len() > picture::MAX_BYTES {
        return Err(ApiError::TooLarge);
    }
    let shape = kind.shape();
    let drawn = tokio::task::spawn_blocking(move || picture::normalize(&bytes, shape))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|why| ApiError::bad("invalid_picture", why))?;
    let tag = picture::tag();
    state.storage.put(&kind.key(id, &tag), drawn).await?;
    let old: Option<Option<String>> = sqlx::query_scalar(
        "WITH old AS (SELECT pictures -> $3 ->> 'tag' AS tag FROM servers WHERE id = $1 AND owner_id = $2 FOR UPDATE) \
         UPDATE servers SET pictures = pictures || jsonb_build_object($3::text, jsonb_build_object('tag', $4::text)), \
         updated_at = now() WHERE id = $1 AND owner_id = $2 RETURNING (SELECT tag FROM old)",
    )
    .bind(id)
    .bind(user.id)
    .bind(kind.name())
    .bind(&tag)
    .fetch_optional(&state.db)
    .await?;
    let Some(old) = old else {
        // Deleted meanwhile: the new picture belongs to nothing.
        forget_picture(&state, kind.key(id, &tag)).await;
        return Err(ApiError::NotFound);
    };
    if let Some(old) = old.filter(|old| *old != tag) {
        forget_picture(&state, kind.key(id, &old)).await;
    }
    state.server_list.invalidate().await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

async fn remove_picture(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path((id, kind)): Path<(Uuid, String)>,
) -> ApiResult<Json<Server>> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    let old: Option<Option<String>> = sqlx::query_scalar(
        "WITH old AS (SELECT pictures -> $3 ->> 'tag' AS tag FROM servers WHERE id = $1 AND owner_id = $2 FOR UPDATE) \
         UPDATE servers SET pictures = pictures - $3::text, updated_at = now() WHERE id = $1 AND owner_id = $2 \
         RETURNING (SELECT tag FROM old)",
    )
    .bind(id)
    .bind(user.id)
    .bind(kind.name())
    .fetch_optional(&state.db)
    .await?;
    let Some(old) = old else {
        return Err(ApiError::NotFound);
    };
    if let Some(old) = old {
        forget_picture(&state, kind.key(id, &old)).await;
    }
    state.server_list.invalidate().await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

async fn forget_picture(state: &AppState, key: String) {
    if let Err(error) = state.storage.delete(&key).await {
        tracing::warn!(%error, "removing a replaced server picture");
    }
}
