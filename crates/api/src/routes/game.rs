//! The API a ROME VI game server calls, authenticated by its license key:
//! `Authorization: License romevi_sk_…`.
//!
//! **One server per license, enforced.** A server process starts a lease (`POST /session`) with
//! a random instance id it made at startup, then renews it (`POST /heartbeat`) every
//! `heartbeat_seconds`. While a lease is live, no other instance can take it: a second copy
//! started with the same key gets `409 license_in_use`. A lease that is not renewed expires after
//! `lease_seconds`, so a crashed server frees its key within a minute and a half. The check is one
//! conditional upsert on the lease row, so it holds with any number of API instances.
//!
//! **Listing.** A live lease is what the server list shows. The address is where the request came
//! from, never one the server names, so the list cannot be pointed at someone else's machine.
//!
//! **Page.** With its session the server sends its page from server.cfg (name, description,
//! tags, region, extra details, and the SHA-256 of each picture file). The answer's `upload`
//! names the pictures the portal lacks; the server sends each (`PUT /pictures/{kind}`), and the
//! portal draws it again at its fixed size. A picture server.cfg no longer names is removed.
//!
//! **Presence.** Each heartbeat names the portal accounts playing, so their friends see which
//! server they are on, and records the hour's most players for the 24-hour peak.
//!
//! **Assets.** A server with a live lease downloads the newest version of each asset assigned to
//! it, a zip it checks against the SHA-256 listed here.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, FromRequestParts, Path, State};
use axum::http::header::{self, HeaderValue};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::picture;
use crate::routes::servers::LICENSE_PREFIX;
use crate::server_page::{Kind, PageReport};
use crate::state::AppState;
use crate::validate;

pub const LEASE_SECONDS: i64 = 90;
pub const HEARTBEAT_SECONDS: i64 = 30;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/session", post(start_session))
        .route("/heartbeat", post(heartbeat))
        .route("/release", post(release))
        .route(
            "/pictures/{kind}",
            put(put_picture).layer(DefaultBodyLimit::max(picture::MAX_BYTES + 64 * 1024)),
        )
        .route("/assets", get(assets))
        .route("/assets/{version}/package", get(asset_package))
}

/// The server a license key belongs to.
pub struct License {
    pub server_id: Uuid,
    /// The account that owns the server: always an admin on it.
    pub owner_id: Uuid,
    pub max_slots: Option<i32>,
}

impl FromRequestParts<AppState> for License {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let value = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| ApiError::denied("license_missing", "send the license key: Authorization: License <key>"))?;
        let key = value
            .strip_prefix("License ")
            .or_else(|| value.strip_prefix("Bearer "))
            .map(str::trim)
            .filter(|k| k.starts_with(LICENSE_PREFIX) && k.len() <= 96)
            .ok_or_else(|| ApiError::denied("license_invalid", "that is not a ROME VI license key"))?;
        let hash = crypto::sha256(key.as_bytes());
        check(&state.limits.game, &hash.to_vec())?;
        let row: Option<(Uuid, Uuid, Option<i32>, bool)> = sqlx::query_as(
            "SELECT s.id, s.owner_id, p.max_slots, u.disabled_at IS NOT NULL FROM servers s JOIN users u ON u.id = s.owner_id \
             JOIN plans p ON p.id = u.plan_id WHERE s.license_hash = $1",
        )
        .bind(&hash[..])
        .fetch_optional(&state.db)
        .await?;
        match row {
            Some((server_id, owner_id, max_slots, false)) => Ok(License { server_id, owner_id, max_slots }),
            Some((_, _, _, true)) => Err(ApiError::Forbidden("the account that owns this license is disabled")),
            None => Err(ApiError::denied("license_invalid", "this license key is unknown or was rotated")),
        }
    }
}

#[derive(Deserialize)]
struct StartSession {
    instance_id: Uuid,
    port: u16,
    #[serde(default)]
    hostname: String,
    #[serde(default)]
    game_mode: String,
    #[serde(default)]
    version: String,
    #[serde(default)]
    players: i32,
    #[serde(default)]
    max_players: i32,
    /// Absent from older servers: their page is left as it is.
    #[serde(default)]
    page: Option<PageReport>,
}

#[derive(Serialize)]
struct Lease {
    server_id: Uuid,
    lease_seconds: i64,
    heartbeat_seconds: i64,
    /// The most players the plan allows; the server should not accept more.
    max_players: i32,
    /// The owner's account id (the `sub` of their join tickets): the server makes them admin.
    owner_id: Uuid,
    /// The pictures to send (`PUT /pictures/{kind}`): only in a session's answer.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    upload: Vec<Kind>,
}

/// The slots the server reports, capped by the plan (no report: the plan's cap), and players
/// within that.
fn clamp_players(players: i32, max: i32, slots: Option<i32>) -> (i32, i32) {
    let cap = slots.unwrap_or(1024).clamp(0, 1024);
    let max = if max <= 0 { cap } else { max.min(cap) };
    (players.clamp(0, max), max)
}

fn short(value: &str, max: usize) -> ApiResult<String> {
    validate::text(value, "invalid_field", 0, max)
}

async fn start_session(
    State(state): State<AppState>,
    ip: ClientIp,
    license: License,
    Json(body): Json<StartSession>,
) -> ApiResult<Json<Lease>> {
    if body.port == 0 {
        return Err(ApiError::bad("invalid_port", "the port must be 1 to 65535"));
    }
    let (players, max_players) = clamp_players(body.players, body.max_players, license.max_slots);
    let taken = sqlx::query_scalar::<_, Uuid>(
        "INSERT INTO server_leases (server_id, instance_id, address, port, hostname, game_mode, version, players, \
             max_players, started_at, heartbeat_at, expires_at) \
         VALUES ($1, $2, $3::inet, $4, $5, $6, $7, $8, $9, now(), now(), now() + make_interval(secs => $10)) \
         ON CONFLICT (server_id) DO UPDATE SET \
             started_at = CASE WHEN server_leases.instance_id = EXCLUDED.instance_id \
                 THEN server_leases.started_at ELSE now() END, \
             instance_id = EXCLUDED.instance_id, address = EXCLUDED.address, port = EXCLUDED.port, \
             hostname = EXCLUDED.hostname, game_mode = EXCLUDED.game_mode, version = EXCLUDED.version, \
             players = EXCLUDED.players, max_players = EXCLUDED.max_players, heartbeat_at = now(), \
             expires_at = EXCLUDED.expires_at \
         WHERE server_leases.instance_id = EXCLUDED.instance_id OR server_leases.expires_at <= now() \
         RETURNING server_id",
    )
    .bind(license.server_id)
    .bind(body.instance_id)
    .bind(ip.0.to_string())
    .bind(i32::from(body.port))
    .bind(validate::shown(&body.hostname, "invalid_hostname", 0, 64)?)
    .bind(short(&body.game_mode, 32)?)
    .bind(short(&body.version, 32)?)
    .bind(players)
    .bind(max_players)
    .bind(LEASE_SECONDS as f64)
    .fetch_optional(&state.db)
    .await?;
    if taken.is_none() {
        let left: i64 = sqlx::query_scalar(
            "SELECT greatest(0, ceil(extract(epoch FROM expires_at - now())))::bigint FROM server_leases WHERE server_id = $1",
        )
        .bind(license.server_id)
        .fetch_optional(&state.db)
        .await?
        .unwrap_or(0);
        return Err(ApiError::conflict(
            "license_in_use",
            format!("another server is running with this license; it frees up {left} seconds after that server stops"),
        ));
    }
    record_peak(&state, license.server_id, players).await?;
    let upload = match body.page {
        Some(page) => update_page(&state, license.server_id, &body.hostname, page).await?,
        None => Vec::new(),
    };
    state.server_list.invalidate().await;
    Ok(Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
        owner_id: license.owner_id,
        upload,
    }))
}

/// Stores the page server.cfg describes; answers the pictures the portal does not have yet.
async fn update_page(state: &AppState, server_id: Uuid, hostname: &str, page: PageReport) -> ApiResult<Vec<Kind>> {
    let page = page.check()?;
    let hostname = validate::shown(hostname, "invalid_hostname", 0, 64)?;
    let mut tx = state.db.begin().await?;
    let stored: serde_json::Value = sqlx::query_scalar("SELECT pictures FROM servers WHERE id = $1 FOR UPDATE")
        .bind(server_id)
        .fetch_one(&mut *tx)
        .await?;
    let mut kept = serde_json::Map::new();
    let mut upload = Vec::new();
    let mut gone = Vec::new();
    for kind in Kind::ALL {
        let current = stored.get(kind.name());
        let wanted = page.pictures.iter().find(|(k, _)| *k == kind).map(|(_, hash)| hash);
        let same = current.and_then(|c| c.get("source")).and_then(|s| s.as_str()) == wanted.map(String::as_str);
        match (current, wanted) {
            (Some(c), Some(_)) if same => {
                kept.insert(kind.name().into(), c.clone());
            }
            (current, wanted) => {
                if let Some(tag) = current.and_then(|c| c.get("tag")).and_then(|t| t.as_str()) {
                    gone.push(kind.key(server_id, tag));
                }
                if wanted.is_some() {
                    upload.push(kind);
                }
            }
        }
    }
    sqlx::query(
        "UPDATE servers SET hostname = $2, description = $3, tags = $4, region = $5, details = $6, pictures = $7, \
         updated_at = now() WHERE id = $1",
    )
    .bind(server_id)
    .bind((!hostname.is_empty()).then_some(hostname))
    .bind(&page.description)
    .bind(&page.tags)
    .bind(&page.region)
    .bind(serde_json::to_value(&page.details).map_err(anyhow::Error::from)?)
    .bind(serde_json::Value::Object(kept))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    for key in gone {
        if let Err(error) = state.storage.delete(&key).await {
            tracing::warn!(%error, "removing a replaced server picture");
        }
    }
    Ok(upload)
}

/// One picture of the page, the file server.cfg names; the portal draws it again at its size.
async fn put_picture(
    State(state): State<AppState>,
    license: License,
    headers: axum::http::HeaderMap,
    Path(kind): Path<String>,
    bytes: Bytes,
) -> ApiResult<StatusCode> {
    let kind = Kind::parse(&kind).ok_or(ApiError::NotFound)?;
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    if bytes.is_empty() || bytes.len() > picture::MAX_BYTES {
        return Err(ApiError::bad("invalid_picture", "a picture is at most 4 MB"));
    }
    let source = hex(&crypto::sha256(&bytes));
    let shape = kind.shape();
    let drawn = tokio::task::spawn_blocking(move || picture::normalize(&bytes, shape))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|why| ApiError::bad("invalid_picture", why))?;
    let tag = picture::tag();
    state.storage.put(&kind.key(license.server_id, &tag), drawn).await?;
    let old: Option<String> = sqlx::query_scalar(
        "WITH old AS (SELECT pictures -> $2 ->> 'tag' AS tag FROM servers WHERE id = $1 FOR UPDATE) \
         UPDATE servers SET pictures = pictures || jsonb_build_object($2::text, jsonb_build_object('tag', $3::text, 'source', $4::text)), \
         updated_at = now() WHERE id = $1 RETURNING (SELECT tag FROM old)",
    )
    .bind(license.server_id)
    .bind(kind.name())
    .bind(&tag)
    .bind(&source)
    .fetch_one(&state.db)
    .await?;
    if let Some(old) = old.filter(|old| *old != tag)
        && let Err(error) = state.storage.delete(&kind.key(license.server_id, &old)).await
    {
        tracing::warn!(%error, "removing a replaced server picture");
    }
    state.server_list.invalidate().await;
    Ok(StatusCode::NO_CONTENT)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The most players this hour; the 24-hour peak is the largest of the last 24 hours.
async fn record_peak(state: &AppState, server_id: Uuid, players: i32) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO server_player_hours (server_id, hour, peak) VALUES ($1, date_trunc('hour', now()), $2) \
         ON CONFLICT (server_id, hour) DO UPDATE SET peak = greatest(server_player_hours.peak, EXCLUDED.peak)",
    )
    .bind(server_id)
    .bind(players)
    .execute(&state.db)
    .await?;
    Ok(())
}

/// Who plays on the server now: these accounts (those that exist), no one else.
async fn record_presence(state: &AppState, server_id: Uuid, accounts: &[Uuid]) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM server_presence WHERE server_id = $1 AND NOT (user_id = ANY($2))")
        .bind(server_id)
        .bind(accounts)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO server_presence (user_id, server_id, seen_at) SELECT id, $1, now() FROM users WHERE id = ANY($2) \
         ON CONFLICT (user_id) DO UPDATE SET server_id = EXCLUDED.server_id, seen_at = now()",
    )
    .bind(server_id)
    .bind(accounts)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[derive(Deserialize)]
struct Heartbeat {
    instance_id: Uuid,
    #[serde(default)]
    players: i32,
    #[serde(default)]
    max_players: i32,
    /// The portal accounts playing now; absent from older servers (presence is left alone).
    #[serde(default)]
    accounts: Option<Vec<String>>,
}

async fn heartbeat(State(state): State<AppState>, license: License, Json(body): Json<Heartbeat>) -> ApiResult<Json<Lease>> {
    let (players, max_players) = clamp_players(body.players, body.max_players, license.max_slots);
    let renewed = sqlx::query(
        "UPDATE server_leases SET players = $3, max_players = $4, heartbeat_at = now(), \
         expires_at = now() + make_interval(secs => $5) \
         WHERE server_id = $1 AND instance_id = $2 AND expires_at > now()",
    )
    .bind(license.server_id)
    .bind(body.instance_id)
    .bind(players)
    .bind(max_players)
    .bind(LEASE_SECONDS as f64)
    .execute(&state.db)
    .await?
    .rows_affected();
    if renewed == 0 {
        return Err(ApiError::conflict("lease_lost", "this server no longer holds the license; start a new session"));
    }
    record_peak(&state, license.server_id, players).await?;
    if let Some(accounts) = body.accounts {
        // No more than the seats it has; anything that is not an account id is ignored.
        let ids: Vec<Uuid> = accounts.iter().filter_map(|a| a.parse().ok()).take(usize::try_from(max_players).unwrap_or(0)).collect();
        record_presence(&state, license.server_id, &ids).await?;
    }
    Ok(Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
        owner_id: license.owner_id,
        upload: Vec::new(),
    }))
}

#[derive(Deserialize)]
struct Release {
    instance_id: Uuid,
}

/// A clean shutdown: frees the license at once.
async fn release(State(state): State<AppState>, license: License, Json(body): Json<Release>) -> ApiResult<StatusCode> {
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1 AND instance_id = $2")
        .bind(license.server_id)
        .bind(body.instance_id)
        .execute(&state.db)
        .await?;
    sqlx::query("DELETE FROM server_presence WHERE server_id = $1").bind(license.server_id).execute(&state.db).await?;
    state.server_list.invalidate().await;
    Ok(StatusCode::NO_CONTENT)
}

/// The instance must hold the live lease: `X-ROMEVI-Instance` on GETs, `instance_id` in bodies.
async fn require_lease(state: &AppState, server_id: Uuid, instance: Uuid) -> ApiResult<()> {
    let live: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM server_leases WHERE server_id = $1 AND instance_id = $2 AND expires_at > now())",
    )
    .bind(server_id)
    .bind(instance)
    .fetch_one(&state.db)
    .await?;
    if live {
        Ok(())
    } else {
        Err(ApiError::conflict("lease_lost", "start a session with this license first"))
    }
}

fn instance_header(parts: &axum::http::HeaderMap) -> ApiResult<Uuid> {
    parts
        .get("x-romevi-instance")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| ApiError::bad("instance_missing", "send X-ROMEVI-Instance: <instance id>"))
}

#[derive(Serialize, sqlx::FromRow)]
struct AssignedAsset {
    asset_id: Uuid,
    name: String,
    version_id: Uuid,
    version: i32,
    size: i64,
    /// SHA-256 of the package (hex), to check it after download.
    sha256: String,
}

async fn assets(
    State(state): State<AppState>,
    license: License,
    headers: axum::http::HeaderMap,
) -> ApiResult<Json<Vec<AssignedAsset>>> {
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    Ok(Json(
        sqlx::query_as::<_, AssignedAsset>(
            "SELECT a.id AS asset_id, a.name, v.id AS version_id, v.version, v.size, encode(v.sha256, 'hex') AS sha256 \
             FROM asset_servers x JOIN assets a ON a.id = x.asset_id \
             JOIN LATERAL (SELECT * FROM asset_versions WHERE asset_id = a.id AND withdrawn_at IS NULL ORDER BY version DESC LIMIT 1) v ON true \
             WHERE x.server_id = $1 ORDER BY a.name",
        )
        .bind(license.server_id)
        .fetch_all(&state.db)
        .await?,
    ))
}

/// The newest version of an asset assigned to this server (older versions are not served).
async fn assigned_version(state: &AppState, server_id: Uuid, version_id: Uuid) -> ApiResult<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT v.storage_key FROM asset_versions v JOIN asset_servers x ON x.asset_id = v.asset_id \
         WHERE v.id = $1 AND x.server_id = $2 \
         AND v.version = (SELECT max(version) FROM asset_versions WHERE asset_id = v.asset_id AND withdrawn_at IS NULL)",
    )
    .bind(version_id)
    .bind(server_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

/// The package: a redirect to a short-lived storage URL, or the bytes.
async fn asset_package(
    State(state): State<AppState>,
    license: License,
    headers: axum::http::HeaderMap,
    Path(version_id): Path<Uuid>,
) -> ApiResult<Response> {
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    let storage_key = assigned_version(&state, license.server_id, version_id).await?;
    if let Some(url) = state.storage.signed_get(&storage_key, std::time::Duration::from_secs(300)).await? {
        let mut response = StatusCode::FOUND.into_response();
        response.headers_mut().insert(header::LOCATION, HeaderValue::from_str(&url).map_err(anyhow::Error::from)?);
        return Ok(response);
    }
    let bytes = state.storage.get(&storage_key).await?;
    Ok((
        [(header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream"))],
        bytes,
    )
        .into_response())
}
