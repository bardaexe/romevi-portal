//! Downloads: the launcher, the client builds and the dedicated server, per channel and system.
//! The dev channel is for the developer role. Files live in storage (R2).
//!
//! Release tooling uploads a file to storage itself, then registers it here with the release
//! token (`Authorization: Bearer …`). Registration checks the file is there.

use std::time::Duration;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::http::request::Parts;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{is_unique, ApiError, ApiResult};
use crate::session::{role, MaybeAuth};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/downloads", get(latest))
        .route("/downloads/history", get(history))
        .route("/downloads/{id}", get(link))
        .route("/downloads/{id}/file", get(file))
        .route("/releases", axum::routing::post(register))
        .route("/releases/{id}", delete(unregister))
}

const CHANNELS: [&str; 4] = ["release", "beta", "alpha", "dev"];
const PRODUCTS: [&str; 3] = ["launcher", "build", "server"];
const PLATFORMS: [&str; 4] = ["windows", "linux", "macos", "any"];

#[derive(Serialize, sqlx::FromRow)]
struct Release {
    id: Uuid,
    product: String,
    channel: String,
    platform: String,
    version: String,
    file_name: String,
    size: i64,
    sha256: String,
    notes: String,
    #[serde(with = "time::serde::rfc3339")]
    published_at: OffsetDateTime,
}

const SELECT: &str = "SELECT id, product, channel, platform, version, file_name, size, encode(sha256, 'hex') AS sha256, notes, published_at FROM releases";

fn channels_for(user: &MaybeAuth) -> Vec<&'static str> {
    let developer = user.0.as_ref().is_some_and(|u| u.has_role(role::DEVELOPER));
    CHANNELS.into_iter().filter(|c| *c != "dev" || developer).collect()
}

/// The newest release of each product on each channel and system the caller may see.
async fn latest(State(state): State<AppState>, user: MaybeAuth) -> ApiResult<Json<Vec<Release>>> {
    let channels = channels_for(&user);
    Ok(Json(
        sqlx::query_as::<_, Release>(&format!(
            "SELECT DISTINCT ON (product, channel, platform) * FROM ({SELECT}) r WHERE channel = ANY($1) \
             ORDER BY product, channel, platform, published_at DESC"
        ))
        .bind(&channels)
        .fetch_all(&state.db)
        .await?,
    ))
}

#[derive(Deserialize)]
struct HistoryQuery {
    product: String,
    channel: String,
    platform: Option<String>,
}

async fn history(State(state): State<AppState>, user: MaybeAuth, Query(q): Query<HistoryQuery>) -> ApiResult<Json<Vec<Release>>> {
    if !channels_for(&user).contains(&q.channel.as_str()) {
        return Err(ApiError::NotFound);
    }
    Ok(Json(
        sqlx::query_as::<_, Release>(&format!(
            "{SELECT} WHERE product = $1 AND channel = $2 AND ($3::text IS NULL OR platform = $3) \
             ORDER BY published_at DESC LIMIT 50"
        ))
        .bind(&q.product)
        .bind(&q.channel)
        .bind(&q.platform)
        .fetch_all(&state.db)
        .await?,
    ))
}

async fn visible(state: &AppState, user: &MaybeAuth, id: Uuid) -> ApiResult<(String, String)> {
    let channels = channels_for(user);
    sqlx::query_as::<_, (String, String)>("SELECT storage_key, file_name FROM releases WHERE id = $1 AND channel = ANY($2)")
        .bind(id)
        .bind(&channels)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)
}

#[derive(Serialize)]
struct Link {
    url: String,
}

async fn link(State(state): State<AppState>, user: MaybeAuth, Path(id): Path<Uuid>) -> ApiResult<Json<Link>> {
    let (key, _) = visible(&state, &user, id).await?;
    let url = match state.storage.signed_get(&key, Duration::from_secs(600)).await? {
        Some(url) => url,
        None => format!("/api/v1/downloads/{id}/file"),
    };
    Ok(Json(Link { url }))
}

/// The file through the API, when storage cannot sign URLs (development).
async fn file(State(state): State<AppState>, user: MaybeAuth, Path(id): Path<Uuid>) -> ApiResult<Response> {
    let (key, file_name) = visible(&state, &user, id).await?;
    let bytes = state.storage.get(&key).await?;
    let disposition = format!("attachment; filename=\"{}\"", file_name.replace(['"', '\\', '\r', '\n'], "_"));
    Ok((
        [
            (header::CONTENT_TYPE, HeaderValue::from_static("application/octet-stream")),
            (header::CONTENT_DISPOSITION, HeaderValue::from_str(&disposition).map_err(anyhow::Error::from)?),
        ],
        bytes,
    )
        .into_response())
}

/// Release tooling, by `Authorization: Bearer <PORTAL_RELEASE_TOKEN>`.
struct ReleaseTool;

impl FromRequestParts<AppState> for ReleaseTool {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let expected = state.config.release_token.as_ref().ok_or(ApiError::Unavailable("release registration"))?;
        let given = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or_default();
        if crypto::same(&crypto::sha256(given.as_bytes()), &crypto::sha256(expected.as_bytes())) {
            Ok(ReleaseTool)
        } else {
            Err(ApiError::Unauthorized)
        }
    }
}

#[derive(Deserialize)]
struct NewRelease {
    product: String,
    channel: String,
    /// windows, linux, macos, or any (the default) when one file fits every system.
    #[serde(default = "any_platform")]
    platform: String,
    version: String,
    file_name: String,
    storage_key: String,
    size: i64,
    sha256: String,
    #[serde(default)]
    notes: String,
}

fn any_platform() -> String {
    "any".into()
}

async fn register(State(state): State<AppState>, _: ReleaseTool, Json(body): Json<NewRelease>) -> ApiResult<(StatusCode, Json<Release>)> {
    if !PRODUCTS.contains(&body.product.as_str()) || !CHANNELS.contains(&body.channel.as_str()) || !PLATFORMS.contains(&body.platform.as_str()) {
        return Err(ApiError::bad(
            "invalid_release",
            "product is launcher, build or server; channel is release, beta, alpha or dev; platform is windows, linux, macos or any",
        ));
    }
    let sha = hex::decode(body.sha256.trim()).ok().filter(|b| b.len() == 32).ok_or(ApiError::bad("invalid_release", "sha256 must be 64 hex digits"))?;
    if !state.storage.exists(&body.storage_key).await.unwrap_or(false) {
        return Err(ApiError::bad("missing_file", "upload the file to storage_key first"));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO releases (id, product, channel, platform, version, file_name, storage_key, size, sha256, notes) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(&body.product)
    .bind(&body.channel)
    .bind(&body.platform)
    .bind(body.version.trim())
    .bind(body.file_name.trim())
    .bind(&body.storage_key)
    .bind(body.size)
    .bind(&sha)
    .bind(&body.notes)
    .execute(&state.db)
    .await
    .map_err(|e| {
        if is_unique(&e, "releases_product_channel_platform_version_key") {
            ApiError::conflict("release_exists", "that version is already registered on this channel for this system")
        } else {
            e.into()
        }
    })?;
    let release = sqlx::query_as::<_, Release>(&format!("{SELECT} WHERE id = $1")).bind(id).fetch_one(&state.db).await?;
    Ok((StatusCode::CREATED, Json(release)))
}

async fn unregister(State(state): State<AppState>, _: ReleaseTool, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
    let gone = sqlx::query("DELETE FROM releases WHERE id = $1").bind(id).execute(&state.db).await?.rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
