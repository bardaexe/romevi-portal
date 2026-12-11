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
//! **Assets.** A server with a live lease gets the assets assigned to it: an encrypted package and,
//! on request, the package key sealed to a one-time X25519 key the server process just made.

use axum::extract::{FromRequestParts, Path, State};
use axum::http::header::{self, HeaderValue};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::routes::servers::LICENSE_PREFIX;
use crate::state::AppState;
use crate::validate;

pub const LEASE_SECONDS: i64 = 90;
pub const HEARTBEAT_SECONDS: i64 = 30;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/session", post(start_session))
        .route("/heartbeat", post(heartbeat))
        .route("/release", post(release))
        .route("/assets", get(assets))
        .route("/assets/{version}/key", post(asset_key))
        .route("/assets/{version}/package", get(asset_package))
}

/// The server a license key belongs to.
pub struct License {
    pub server_id: Uuid,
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
        let row: Option<(Uuid, Option<i32>, bool)> = sqlx::query_as(
            "SELECT s.id, p.max_slots, u.disabled_at IS NOT NULL FROM servers s JOIN users u ON u.id = s.owner_id \
             JOIN plans p ON p.id = u.plan_id WHERE s.license_hash = $1",
        )
        .bind(&hash[..])
        .fetch_optional(&state.db)
        .await?;
        match row {
            Some((server_id, max_slots, false)) => Ok(License { server_id, max_slots }),
            Some((_, _, true)) => Err(ApiError::Forbidden("the account that owns this license is disabled")),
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
}

#[derive(Serialize)]
struct Lease {
    server_id: Uuid,
    lease_seconds: i64,
    heartbeat_seconds: i64,
    /// The most players the plan allows; the server should not accept more.
    max_players: i32,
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
    .bind(short(&body.hostname, 64)?)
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
    state.server_list.invalidate().await;
    Ok(Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
    }))
}

#[derive(Deserialize)]
struct Heartbeat {
    instance_id: Uuid,
    #[serde(default)]
    players: i32,
    #[serde(default)]
    max_players: i32,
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
    Ok(Json(Lease {
        server_id: license.server_id,
        lease_seconds: LEASE_SECONDS,
        heartbeat_seconds: HEARTBEAT_SECONDS,
        max_players,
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
    /// SHA-256 of the decrypted package (hex), to check it after decryption.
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
             JOIN LATERAL (SELECT * FROM asset_versions WHERE asset_id = a.id ORDER BY version DESC LIMIT 1) v ON true \
             WHERE x.server_id = $1 ORDER BY a.name",
        )
        .bind(license.server_id)
        .fetch_all(&state.db)
        .await?,
    ))
}

/// The newest version of an asset assigned to this server (older versions are not served).
async fn assigned_version(state: &AppState, server_id: Uuid, version_id: Uuid) -> ApiResult<(String, Vec<u8>)> {
    sqlx::query_as::<_, (String, Vec<u8>)>(
        "SELECT v.storage_key, v.wrapped_key FROM asset_versions v JOIN asset_servers x ON x.asset_id = v.asset_id \
         WHERE v.id = $1 AND x.server_id = $2 \
         AND v.version = (SELECT max(version) FROM asset_versions WHERE asset_id = v.asset_id)",
    )
    .bind(version_id)
    .bind(server_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or(ApiError::NotFound)
}

#[derive(Deserialize)]
struct KeyRequest {
    instance_id: Uuid,
    /// The server's one-time X25519 public key, base64 (32 bytes).
    public_key: String,
}

#[derive(Serialize)]
struct SealedKey {
    /// The package key, sealed to `public_key` (see `crypto::seal_to`), base64.
    sealed_key: String,
}

pub fn key_context(version_id: Uuid) -> String {
    format!("romevi-asset-key:{version_id}")
}

pub fn package_context(version_id: Uuid) -> String {
    format!("romevi-asset-package:{version_id}")
}

async fn asset_key(
    State(state): State<AppState>,
    license: License,
    Path(version_id): Path<Uuid>,
    Json(body): Json<KeyRequest>,
) -> ApiResult<Json<SealedKey>> {
    require_lease(&state, license.server_id, body.instance_id).await?;
    let public: [u8; 32] = STANDARD
        .decode(body.public_key.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| ApiError::bad("invalid_public_key", "public_key must be 32 bytes, base64"))?;
    let (_, wrapped) = assigned_version(&state, license.server_id, version_id).await?;
    let data_key = crypto::open(&state.config.master_key, &wrapped, key_context(version_id).as_bytes())?;
    let sealed = crypto::seal_to(&public, &data_key, key_context(version_id).as_bytes());
    Ok(Json(SealedKey { sealed_key: STANDARD.encode(sealed) }))
}

/// The encrypted package: a redirect to a short-lived storage URL, or the bytes.
async fn asset_package(
    State(state): State<AppState>,
    license: License,
    headers: axum::http::HeaderMap,
    Path(version_id): Path<Uuid>,
) -> ApiResult<Response> {
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    let (storage_key, _) = assigned_version(&state, license.server_id, version_id).await?;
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
