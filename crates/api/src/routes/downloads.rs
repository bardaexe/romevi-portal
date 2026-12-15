// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Downloads: the launcher, the client builds and the dedicated server, per channel and system.
//! The dev channel is for the developer role: it is not listed and its files are not served to
//! anyone else. Files live in storage (R2).
//!
//! Reading is open to the browser session and to the launcher's access token (`Viewer`), so the
//! launcher installs each channel's newest client from here under the same rule. The token is
//! accepted by these reads only, as by `routes::launcher`.
//!
//! Release tooling (scripts/publish-release.py), with the release token (`Authorization: Bearer
//! …`): asks for an upload link (`POST /releases/uploads`), sends the file straight to storage
//! with it, then registers the release. Registration checks the file is there.

use std::time::Duration;

use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderValue};
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult, is_unique};
use crate::session::{MaybeAuth, User, role};
use crate::state::AppState;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/downloads", get(latest))
        .route("/downloads/history", get(history))
        .route("/downloads/{id}", get(link))
        .route("/downloads/{id}/file", get(file))
        .route("/releases", get(builds).post(register))
        .route("/releases/uploads", axum::routing::post(upload_link))
        .route("/releases/{id}", delete(unregister).patch(edit))
}

const CHANNELS: [&str; 4] = ["release", "beta", "alpha", "dev"];
const PRODUCTS: [&str; 4] = ["launcher", "build", "client", "server"];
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

/// Who reads the Downloads: the browser session's user, else the launcher's (its access token),
/// else no one (the public channels only).
struct Viewer(Option<User>);

impl FromRequestParts<AppState> for Viewer {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        if let MaybeAuth(Some(user)) = MaybeAuth::from_request_parts(parts, state).await? {
            return Ok(Viewer(Some(user)));
        }
        if crate::routes::launcher::bearer(&parts.headers).is_none() {
            return Ok(Viewer(None));
        }
        // A token that is not (or no longer) a launcher's is refused, so the launcher signs in again
        // rather than silently losing the Dev channel.
        match crate::routes::launcher::load(&parts.headers, state).await? {
            Some(user) => Ok(Viewer(Some(user))),
            None => Err(ApiError::Unauthorized),
        }
    }
}

fn channels_for(user: &Viewer) -> Vec<&'static str> {
    let developer = user.0.as_ref().is_some_and(|u| u.has_role(role::DEVELOPER));
    CHANNELS
        .into_iter()
        .filter(|c| *c != "dev" || developer)
        .collect()
}

/// The newest release of each product on each channel and system the caller may see.
async fn latest(State(state): State<AppState>, user: Viewer) -> ApiResult<Json<Vec<Release>>> {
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

async fn history(
    State(state): State<AppState>,
    user: Viewer,
    Query(q): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<Release>>> {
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

async fn visible(state: &AppState, user: &Viewer, id: Uuid) -> ApiResult<(String, String)> {
    let channels = channels_for(user);
    sqlx::query_as::<_, (String, String)>(
        "SELECT storage_key, file_name FROM releases WHERE id = $1 AND channel = ANY($2)",
    )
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

async fn link(
    State(state): State<AppState>,
    user: Viewer,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Link>> {
    let (key, _) = visible(&state, &user, id).await?;
    let url = match state
        .storage
        .signed_get(&key, Duration::from_secs(600))
        .await?
    {
        Some(url) => url,
        None => format!("/api/v1/downloads/{id}/file"),
    };
    Ok(Json(Link { url }))
}

/// The file through the API, when storage cannot sign URLs (development).
async fn file(
    State(state): State<AppState>,
    user: Viewer,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let (key, file_name) = visible(&state, &user, id).await?;
    let bytes = state.storage.get(&key).await?;
    let disposition = format!(
        "attachment; filename=\"{}\"",
        file_name.replace(['"', '\\', '\r', '\n'], "_")
    );
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/octet-stream"),
            ),
            (
                header::CONTENT_DISPOSITION,
                HeaderValue::from_str(&disposition).map_err(anyhow::Error::from)?,
            ),
        ],
        bytes,
    )
        .into_response())
}

/// Release tooling, by `Authorization: Bearer <PORTAL_RELEASE_TOKEN>`.
struct ReleaseTool;

impl FromRequestParts<AppState> for ReleaseTool {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let expected = state
            .config
            .release_token
            .as_ref()
            .ok_or(ApiError::Unavailable("release registration"))?;
        let given = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or_default();
        if crypto::same(
            &crypto::sha256(given.as_bytes()),
            &crypto::sha256(expected.as_bytes()),
        ) {
            Ok(ReleaseTool)
        } else {
            Err(ApiError::Unauthorized)
        }
    }
}

#[derive(Deserialize)]
struct NewUpload {
    product: String,
    channel: String,
    #[serde(default = "any_platform")]
    platform: String,
    version: String,
    file_name: String,
}

#[derive(Serialize)]
struct UploadLink {
    storage_key: String,
    /// PUT the file here within the hour.
    url: String,
}

/// A name that is safe as one path segment of a storage key.
fn segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && !value.starts_with('.')
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-+".contains(&b))
}

fn check_kind(product: &str, channel: &str, platform: &str) -> ApiResult<()> {
    if !PRODUCTS.contains(&product)
        || !CHANNELS.contains(&channel)
        || !PLATFORMS.contains(&platform)
    {
        return Err(ApiError::bad(
            "invalid_release",
            "product is launcher, build, client or server; channel is release, beta, alpha or dev; platform is windows, linux, macos or any",
        ));
    }
    Ok(())
}

/// Where a release's file goes, and a link to put it there. A key already holding a file is
/// refused: a published file never changes under its checksum.
async fn upload_link(
    State(state): State<AppState>,
    _: ReleaseTool,
    Json(body): Json<NewUpload>,
) -> ApiResult<Json<UploadLink>> {
    check_kind(&body.product, &body.channel, &body.platform)?;
    let (version, file_name) = (body.version.trim(), body.file_name.trim());
    if !segment(version) || !segment(file_name) {
        return Err(ApiError::bad(
            "invalid_release",
            "version and file_name are letters, digits and . _ - +",
        ));
    }
    let storage_key = format!(
        "releases/{}/{}/{}/{version}/{file_name}",
        body.product, body.channel, body.platform
    );
    if state.storage.exists(&storage_key).await? {
        return Err(ApiError::conflict(
            "release_exists",
            "a file is already uploaded for that release",
        ));
    }
    let url = state
        .storage
        .signed_put(&storage_key, Duration::from_secs(3600))
        .await?
        .ok_or(ApiError::Unavailable(
            "upload links (storage cannot sign URLs)",
        ))?;
    Ok(Json(UploadLink { storage_key, url }))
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
    /// What it was built from (the release CI's commits), up to 200 of `A-Z a-z 0-9 . _ - + : @ /`.
    #[serde(default)]
    source: Option<String>,
}

fn any_platform() -> String {
    "any".into()
}

async fn register(
    State(state): State<AppState>,
    _: ReleaseTool,
    Json(body): Json<NewRelease>,
) -> ApiResult<(StatusCode, Json<Release>)> {
    check_kind(&body.product, &body.channel, &body.platform)?;
    let sha = hex::decode(body.sha256.trim())
        .ok()
        .filter(|b| b.len() == 32)
        .ok_or(ApiError::bad(
            "invalid_release",
            "sha256 must be 64 hex digits",
        ))?;
    if !state
        .storage
        .exists(&body.storage_key)
        .await
        .unwrap_or(false)
    {
        return Err(ApiError::bad(
            "missing_file",
            "upload the file to storage_key first",
        ));
    }
    let source = body
        .source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if source.is_some_and(|s| {
        s.len() > 200
            || !s
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-+:@/".contains(&b))
    }) {
        return Err(ApiError::bad(
            "invalid_release",
            "source is up to 200 letters, digits and . _ - + : @ /",
        ));
    }
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO releases (id, product, channel, platform, version, file_name, storage_key, size, sha256, notes, source) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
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
    .bind(source)
    .execute(&state.db)
    .await
    .map_err(|e| {
        if is_unique(&e, "releases_product_channel_platform_version_key") {
            ApiError::conflict("release_exists", "that version is already registered on this channel for this system")
        } else {
            e.into()
        }
    })?;
    let release = sqlx::query_as::<_, Release>(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    Ok((StatusCode::CREATED, Json(release)))
}

#[derive(Deserialize)]
struct BuildsQuery {
    product: String,
}

#[derive(Serialize, sqlx::FromRow)]
struct Build {
    channel: String,
    platform: String,
    version: String,
    source: Option<String>,
    #[serde(with = "time::serde::rfc3339")]
    published_at: OffsetDateTime,
}

/// Every release of a product on every channel, Dev included, newest first, with what each was
/// built from: the release CI numbers builds from it (one count across the channels, and a build
/// promoted to the next channel keeps its number).
async fn builds(
    State(state): State<AppState>,
    _: ReleaseTool,
    Query(q): Query<BuildsQuery>,
) -> ApiResult<Json<Vec<Build>>> {
    Ok(Json(
        sqlx::query_as::<_, Build>(
            "SELECT channel, platform, version, source, published_at FROM releases \
             WHERE product = $1 ORDER BY published_at DESC",
        )
        .bind(&q.product)
        .fetch_all(&state.db)
        .await?,
    ))
}

#[derive(Deserialize)]
struct EditRelease {
    notes: String,
}

/// Replaces a release's notes (written by CI, corrected afterwards).
async fn edit(
    State(state): State<AppState>,
    _: ReleaseTool,
    Path(id): Path<Uuid>,
    Json(body): Json<EditRelease>,
) -> ApiResult<Json<Release>> {
    let changed = sqlx::query("UPDATE releases SET notes = $2 WHERE id = $1")
        .bind(id)
        .bind(&body.notes)
        .execute(&state.db)
        .await?
        .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    let release = sqlx::query_as::<_, Release>(&format!("{SELECT} WHERE id = $1"))
        .bind(id)
        .fetch_one(&state.db)
        .await?;
    Ok(Json(release))
}

async fn unregister(
    State(state): State<AppState>,
    _: ReleaseTool,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let gone = sqlx::query("DELETE FROM releases WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if gone == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
