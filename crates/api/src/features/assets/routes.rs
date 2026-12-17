// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The asset handlers, apart from uploads.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::model::{Asset, AssetDetail, AssetPatch, Assign, NewAsset, VersionChange};
use super::store;
use super::upload::version_notes;
use crate::features::plans::{plan_for_update, within};
use crate::identity::{Auth, audit};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::validate;
use crate::state::AppState;

/// The most characters in an asset's description.
const DESCRIPTION_MAX: usize = 500;
/// The most servers one request may name.
const MAX_SERVER_IDS: usize = 1000;

/// The owner's asset; 404 when it is not theirs.
pub async fn fetch(state: &AppState, owner: Uuid, id: Uuid) -> ApiResult<Asset> {
    store::one(&state.db, owner, id)
        .await?
        .ok_or(ApiError::NotFound)
}

/// Deletes stored files in the background; a failure is logged.
pub fn delete_later(state: &AppState, keys: Vec<String>) {
    let storage = state.storage.clone();
    tokio::spawn(async move {
        for key in keys {
            if let Err(error) = storage.delete(&key).await {
                tracing::warn!(%error, key, "could not delete an asset file");
            }
        }
    });
}

pub async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Asset>>> {
    Ok(Json(store::owned(&state.db, user.id).await?))
}

pub async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<AssetDetail>> {
    let asset = fetch(&state, user.id, id).await?;
    let versions = store::versions(&state.db, id).await?;
    Ok(Json(AssetDetail { asset, versions }))
}

pub async fn create(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<NewAsset>,
) -> ApiResult<(StatusCode, Json<Asset>)> {
    user.require_trusted()?;
    let name = validate::slug(&body.name, "invalid_name")?;
    let description = validate::text(&body.description, "invalid_description", 0, DESCRIPTION_MAX)?;
    let mut tx = state.db.begin().await?;
    let plan = plan_for_update(&mut tx, user.id).await?;
    within(
        plan.max_assets,
        store::count_owned(&mut tx, user.id).await?,
        "assets",
    )?;
    let id = Uuid::now_v7();
    store::insert(&mut tx, id, user.id, &name, &description).await?;
    tx.commit().await?;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "asset.created",
        json!({ "asset_id": id }),
    )
    .await;
    Ok((StatusCode::CREATED, Json(fetch(&state, user.id, id).await?)))
}

pub async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<AssetPatch>,
) -> ApiResult<Json<Asset>> {
    let description = validate::text(&body.description, "invalid_description", 0, DESCRIPTION_MAX)?;
    if !store::set_description(&state.db, user.id, id, &description).await? {
        return Err(ApiError::NotFound);
    }
    Ok(Json(fetch(&state, user.id, id).await?))
}

pub async fn remove(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let keys = store::version_files(&state.db, user.id, id).await?;
    if !store::delete(&state.db, user.id, id).await? {
        return Err(ApiError::NotFound);
    }
    delete_later(&state, keys);
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "asset.deleted",
        json!({ "asset_id": id }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}

/// Changes a version's notes, or withdraws it (a bad release) and brings it back.
pub async fn update_version(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path((id, version_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<VersionChange>,
) -> ApiResult<StatusCode> {
    let notes = body.notes.as_deref().map(version_notes).transpose()?;
    let changed = store::update_version(
        &state.db,
        user.id,
        id,
        version_id,
        notes.as_deref(),
        body.withdrawn,
    )
    .await?;
    if !changed {
        return Err(ApiError::NotFound);
    }
    store::touch(&mut *state.db.acquire().await?, id).await?;
    if let Some(withdrawn) = body.withdrawn {
        let action = match withdrawn {
            true => "asset.version_withdrawn",
            false => "asset.version_restored",
        };
        let detail = json!({ "asset_id": id, "version_id": version_id });
        audit(&state, Some(user.id), Some(ip), action, detail).await;
    }
    Ok(StatusCode::NO_CONTENT)
}

/// Replaces the servers that may run this asset. Only the caller's own servers.
pub async fn assign(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Assign>,
) -> ApiResult<Json<Asset>> {
    let mut ids = body.server_ids;
    ids.sort();
    ids.dedup();
    if ids.len() > MAX_SERVER_IDS {
        return Err(ApiError::bad("invalid_servers", "too many servers"));
    }
    let mut tx = state.db.begin().await?;
    if !store::lock(&mut tx, user.id, id).await? {
        return Err(ApiError::NotFound);
    }
    if store::count_servers_owned(&mut tx, user.id, &ids).await? != ids.len() as i64 {
        return Err(ApiError::bad(
            "invalid_servers",
            "you can only assign your own servers",
        ));
    }
    store::set_servers(&mut tx, id, &ids).await?;
    tx.commit().await?;
    Ok(Json(fetch(&state, user.id, id).await?))
}
