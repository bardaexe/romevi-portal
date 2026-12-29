// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The release tooling's handlers, with the release token (`ReleaseTool`): an upload link, then
//! the registration; the builds list; notes corrected; a release removed.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use uuid::Uuid;

use super::model::{Build, BuildsQuery, EditRelease, NewRelease, NewUpload, Release, UploadLink};
use super::{CHANNELS, MOD, PLATFORMS, PRODUCTS, manifest, store};
use crate::identity::ReleaseTool;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Where the storage keeps the files of releases.
const RELEASES: &str = "releases/";
/// The most bytes in one path segment of a storage key.
const SEGMENT_MAX: usize = 128;
/// How long an upload link works.
const UPLOAD_LINK_LIFETIME: Duration = Duration::from_secs(3600);
/// The most characters in what a release was built from.
const SOURCE_MAX: usize = 200;
/// Bytes in a SHA-256.
const SHA256_BYTES: usize = 32;

/// A name that is safe as one path segment of a storage key.
fn segment(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= SEGMENT_MAX
        && !value.starts_with('.')
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-+".contains(&byte))
}

/// Whether a storage key is a release's: under [`RELEASES`], each segment a plain name.
fn release_key(key: &str) -> bool {
    key.strip_prefix(RELEASES)
        .is_some_and(|name| name.split('/').all(segment))
}

fn check_kind(product: &str, channel: &str, platform: &str) -> ApiResult<()> {
    if !PRODUCTS.contains(&product)
        || !CHANNELS.contains(&channel)
        || !PLATFORMS.contains(&platform)
    {
        return Err(ApiError::bad(
            "invalid_release",
            "product is launcher, build, client, server, guard or mod; channel is release or dev; platform is windows, linux or any",
        ));
    }
    Ok(())
}

/// Where a release's file goes, and a link to put it there. A version already registered on the
/// channel for the system is refused: a published file never changes under its checksum. A file
/// left at the key by a publish that failed before registering is replaced.
pub async fn upload_link(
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
        "{RELEASES}{}/{}/{}/{version}/{file_name}",
        body.product, body.channel, body.platform
    );
    if store::registered(
        &state.db,
        &body.product,
        &body.channel,
        &body.platform,
        version,
    )
    .await?
    {
        return Err(ApiError::conflict(
            "release_exists",
            "that version is already registered on this channel for this system",
        ));
    }
    let url = state
        .storage
        .signed_put(&storage_key, UPLOAD_LINK_LIFETIME)
        .await?
        .ok_or(ApiError::Unavailable(
            "upload links (storage cannot sign URLs)",
        ))?;
    Ok(Json(UploadLink { storage_key, url }))
}

/// What the release was built from, checked: None when not given.
fn source(text: Option<&str>) -> ApiResult<Option<&str>> {
    let source = text.map(str::trim).filter(|text| !text.is_empty());
    if source.is_some_and(|source| {
        source.len() > SOURCE_MAX
            || !source
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-+:@/".contains(&byte))
    }) {
        return Err(ApiError::bad(
            "invalid_release",
            format!("source is up to {SOURCE_MAX} letters, digits and . _ - + : @ /"),
        ));
    }
    Ok(source)
}

pub async fn register(
    State(state): State<AppState>,
    _: ReleaseTool,
    Json(body): Json<NewRelease>,
) -> ApiResult<(StatusCode, Json<Release>)> {
    check_kind(&body.product, &body.channel, &body.platform)?;
    let sha = hex::decode(body.sha256.trim())
        .ok()
        .filter(|bytes| bytes.len() == SHA256_BYTES)
        .ok_or(ApiError::bad(
            "invalid_release",
            "sha256 must be 64 hex digits",
        ))?;
    if !release_key(&body.storage_key) {
        return Err(ApiError::bad(
            "invalid_release",
            "storage_key is the one the upload link came with",
        ));
    }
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
    let source = source(body.source.as_deref())?;
    let manifest = manifest::signed(&state, &body, &sha).await;
    if body.product == MOD {
        let signed = manifest.as_ref().ok_or(ApiError::Unavailable(
            "releases of the mod (the portal has no release key)",
        ))?;
        if !signed.lists_files {
            return Err(ApiError::bad(
                "unlisted_files",
                "the mod's package is a ZIP with a SHA256SUMS of every file at its root",
            ));
        }
    }
    let manifest = manifest.map(|signed| signed.text);
    let id = Uuid::now_v7();
    store::insert(&state.db, id, &body, &sha, source, manifest.as_deref()).await?;
    let release = store::one(&state.db, id).await?;
    Ok((StatusCode::CREATED, Json(release)))
}

/// Every release of a product on every channel, Dev included, newest first, with what each was
/// built from: the release CI versions builds from it (one count per product across the channels,
/// and a build promoted to the next channel keeps its version).
pub async fn builds(
    State(state): State<AppState>,
    _: ReleaseTool,
    Query(query): Query<BuildsQuery>,
) -> ApiResult<Json<Vec<Build>>> {
    Ok(Json(store::builds(&state.db, &query.product).await?))
}

/// Replaces a release's notes (written by CI, corrected afterwards).
pub async fn edit(
    State(state): State<AppState>,
    _: ReleaseTool,
    Path(id): Path<Uuid>,
    Json(body): Json<EditRelease>,
) -> ApiResult<Json<Release>> {
    if !store::set_notes(&state.db, id, &body.notes).await? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(store::one(&state.db, id).await?))
}

pub async fn unregister(
    State(state): State<AppState>,
    _: ReleaseTool,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if !store::delete(&state.db, id).await? {
        return Err(ApiError::NotFound);
    }
    Ok(StatusCode::NO_CONTENT)
}
