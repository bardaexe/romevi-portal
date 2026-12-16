// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Assets: a user's scripts, that only the servers they pick can run.
//!
//! Each upload becomes a version: the zip is checked (sizes, paths, a manifest) and repacked
//! with the resource's own files, unchanged. Servers download it with their license (see
//! `routes::game`) and check it against its SHA-256.

use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identity::{Auth, audit};
use crate::package::{self, FileEntry};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult, is_unique};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::platform::validate;
use crate::routes::plans::{plan_for_update, plan_of, within};
use crate::state::AppState;

/// Uploads above this never reach the handler, whatever the plan.
pub const UPLOAD_CAP: usize = 64 * 1024 * 1024;
/// Versions kept per asset; older ones are deleted.
const KEEP_VERSIONS: i64 = 10;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).delete(remove))
        .route(
            "/{id}/versions",
            post(upload).layer(DefaultBodyLimit::max(UPLOAD_CAP)),
        )
        .route(
            "/{id}/versions/{version_id}",
            axum::routing::patch(update_version),
        )
        .route("/{id}/servers", put(assign))
}

#[derive(Serialize, sqlx::FromRow)]
struct Asset {
    id: Uuid,
    name: String,
    description: String,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
    #[serde(with = "time::serde::rfc3339")]
    updated_at: OffsetDateTime,
    latest_version: Option<i32>,
    server_ids: Vec<Uuid>,
}

const SELECT: &str = "SELECT a.id, a.name, a.description, a.created_at, a.updated_at, \
    (SELECT max(version) FROM asset_versions v WHERE v.asset_id = a.id AND v.withdrawn_at IS NULL) AS latest_version, \
    coalesce((SELECT array_agg(server_id ORDER BY server_id) FROM asset_servers x WHERE x.asset_id = a.id), '{}') AS server_ids \
    FROM assets a";

async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Asset>>> {
    Ok(Json(
        sqlx::query_as::<_, Asset>(&format!("{SELECT} WHERE a.owner_id = $1 ORDER BY a.name"))
            .bind(user.id)
            .fetch_all(&state.db)
            .await?,
    ))
}

#[derive(Serialize, sqlx::FromRow)]
struct Version {
    id: Uuid,
    version: i32,
    /// The owner's name for it ("1.2.0"); None: shown as v<version>.
    label: Option<String>,
    notes: String,
    /// Withdrawn versions are not sent to servers.
    #[serde(with = "time::serde::rfc3339::option")]
    withdrawn_at: Option<OffsetDateTime>,
    size: i64,
    sha256: String,
    files: sqlx::types::Json<Vec<FileEntry>>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

#[derive(Serialize)]
struct AssetDetail {
    #[serde(flatten)]
    asset: Asset,
    versions: Vec<Version>,
}

async fn fetch(state: &AppState, owner: Uuid, id: Uuid) -> ApiResult<Asset> {
    sqlx::query_as::<_, Asset>(&format!("{SELECT} WHERE a.id = $1 AND a.owner_id = $2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<AssetDetail>> {
    let asset = fetch(&state, user.id, id).await?;
    let versions = sqlx::query_as::<_, Version>(
        "SELECT id, version, label, notes, withdrawn_at, size, encode(sha256, 'hex') AS sha256, files, created_at FROM asset_versions \
         WHERE asset_id = $1 ORDER BY version DESC",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(AssetDetail { asset, versions }))
}

#[derive(Deserialize)]
struct NewAsset {
    name: String,
    #[serde(default)]
    description: String,
}

async fn create(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<NewAsset>,
) -> ApiResult<(StatusCode, Json<Asset>)> {
    user.require_trusted()?;
    let name = validate::slug(&body.name, "invalid_name")?;
    let description = validate::text(&body.description, "invalid_description", 0, 500)?;
    let mut tx = state.db.begin().await?;
    let plan = plan_for_update(&mut tx, user.id).await?;
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM assets WHERE owner_id = $1")
        .bind(user.id)
        .fetch_one(&mut *tx)
        .await?;
    within(plan.max_assets, count, "assets")?;
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO assets (id, owner_id, name, description) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(user.id)
        .bind(&name)
        .bind(&description)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if is_unique(&e, "assets_owner_id_name_key") {
                ApiError::conflict("name_taken", "you already have an asset with that name")
            } else {
                e.into()
            }
        })?;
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

#[derive(Deserialize)]
struct AssetPatch {
    description: String,
}

async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<AssetPatch>,
) -> ApiResult<Json<Asset>> {
    let description = validate::text(&body.description, "invalid_description", 0, 500)?;
    let changed = sqlx::query(
        "UPDATE assets SET description = $3, updated_at = now() WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .bind(&description)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    Ok(Json(fetch(&state, user.id, id).await?))
}

fn delete_later(state: &AppState, keys: Vec<String>) {
    let storage = state.storage.clone();
    tokio::spawn(async move {
        for key in keys {
            if let Err(error) = storage.delete(&key).await {
                tracing::warn!(%error, key, "could not delete an asset file");
            }
        }
    });
}

async fn remove(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let keys: Vec<String> = sqlx::query_scalar(
        "SELECT v.storage_key FROM asset_versions v JOIN assets a ON a.id = v.asset_id WHERE a.id = $1 AND a.owner_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .fetch_all(&state.db)
    .await?;
    let gone = sqlx::query("DELETE FROM assets WHERE id = $1 AND owner_id = $2")
        .bind(id)
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    if gone == 0 {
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

/// An upload: the zip, and the owner's optional version name and notes.
struct Upload {
    zip: Vec<u8>,
    label: Option<String>,
    notes: String,
}

/// A version name: 1 to 32 letters, digits, `.`, `-`, `+` or `_`, like `1.2.0` or `2024-06-beta`.
fn version_label(text: &str) -> ApiResult<Option<String>> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    if text.chars().count() > 32
        || !text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-+_".contains(c))
    {
        return Err(ApiError::bad(
            "invalid_version",
            "a version name is up to 32 letters, digits, dots, dashes, plus signs or underscores",
        ));
    }
    Ok(Some(text.to_owned()))
}

fn version_notes(text: &str) -> ApiResult<String> {
    let text = text.trim();
    if text.chars().count() > 5000 {
        return Err(ApiError::bad(
            "invalid_notes",
            "notes are up to 5000 characters",
        ));
    }
    Ok(text.to_owned())
}

/// Reads the `file` field (stopping as soon as it passes `max` bytes) and the optional
/// `version` and `notes` fields, in any order.
async fn read_upload(mut multipart: Multipart, max: u64) -> ApiResult<Upload> {
    let mut zip = None;
    let (mut label, mut notes) = (None, String::new());
    while let Some(mut field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::bad("invalid_upload", e.body_text()))?
    {
        match field.name() {
            Some("version") | Some("notes") => {
                let name = field.name().unwrap_or_default().to_owned();
                let text = field
                    .text()
                    .await
                    .map_err(|e| ApiError::bad("invalid_upload", e.body_text()))?;
                if text.len() > 32 * 1024 {
                    return Err(ApiError::bad("invalid_upload", "that field is too long"));
                }
                if name == "version" {
                    label = version_label(&text)?;
                } else {
                    notes = version_notes(&text)?;
                }
                continue;
            }
            Some("file") => {}
            _ => continue,
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = field
            .chunk()
            .await
            .map_err(|e| ApiError::bad("invalid_upload", e.body_text()))?
        {
            if (bytes.len() + chunk.len()) as u64 > max {
                return Err(ApiError::PlanLimit(format!(
                    "your plan allows uploads up to {} MB",
                    max / (1024 * 1024)
                )));
            }
            bytes.extend_from_slice(&chunk);
        }
        zip = Some(bytes);
    }
    let zip = zip.ok_or(ApiError::bad(
        "invalid_upload",
        "send the zip as the multipart field `file`",
    ))?;
    Ok(Upload { zip, label, notes })
}

#[derive(Serialize)]
struct Uploaded {
    version_id: Uuid,
    version: i32,
    files: Vec<FileEntry>,
}

async fn upload(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    fetch(&state, user.id, id).await?;
    let plan = plan_of(&state, user.id).await?;
    let max = plan.max_asset_bytes.map_or(UPLOAD_CAP as u64, |m| {
        (m.max(0) as u64).min(UPLOAD_CAP as u64)
    });
    let Upload {
        zip: bytes,
        label,
        notes,
    } = read_upload(multipart, max).await?;

    let packaged = tokio::task::spawn_blocking(move || package::package(&bytes))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|e| ApiError::bad("invalid_package", e.to_string()))?;

    let version_id = Uuid::now_v7();
    let digest = crypto::sha256(&packaged.zip);
    let size = packaged.zip.len() as i64;
    let storage_key = format!("assets/{id}/{version_id}.zip");
    state.storage.put(&storage_key, packaged.zip).await?;

    let inserted = async {
        let mut tx = state.db.begin().await?;
        // Lock the asset so concurrent uploads number their versions one after the other.
        let still_there: Option<Uuid> = sqlx::query_scalar("SELECT id FROM assets WHERE id = $1 AND owner_id = $2 FOR UPDATE")
            .bind(id)
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?;
        if still_there.is_none() {
            return Err(ApiError::NotFound);
        }
        let version: i32 = sqlx::query_scalar("SELECT coalesce(max(version), 0) + 1 FROM asset_versions WHERE asset_id = $1")
            .bind(id)
            .fetch_one(&mut *tx)
            .await?;
        sqlx::query(
            "INSERT INTO asset_versions (id, asset_id, version, label, notes, storage_key, size, sha256, files) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
        )
        .bind(version_id)
        .bind(id)
        .bind(version)
        .bind(&label)
        .bind(&notes)
        .bind(&storage_key)
        .bind(size)
        .bind(&digest[..])
        .bind(sqlx::types::Json(&packaged.files))
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            if is_unique(&e, "asset_versions_label") {
                ApiError::conflict("version_exists", "this asset already has a version with that name")
            } else {
                e.into()
            }
        })?;
        let old: Vec<String> = sqlx::query_scalar(
            "DELETE FROM asset_versions WHERE asset_id = $1 AND version <= $2 - $3 RETURNING storage_key",
        )
        .bind(id)
        .bind(version)
        .bind(KEEP_VERSIONS as i32)
        .fetch_all(&mut *tx)
        .await?;
        sqlx::query("UPDATE assets SET updated_at = now() WHERE id = $1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok::<_, ApiError>((version, old))
    }
    .await;
    let (version, old) = match inserted {
        Ok(v) => v,
        Err(e) => {
            delete_later(&state, vec![storage_key]);
            return Err(e);
        }
    };
    delete_later(&state, old);
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "asset.uploaded",
        json!({ "asset_id": id, "version": version }),
    )
    .await;
    Ok((
        StatusCode::CREATED,
        Json(Uploaded {
            version_id,
            version,
            files: packaged.files,
        }),
    ))
}

#[derive(Deserialize)]
struct VersionChange {
    notes: Option<String>,
    /// true: servers stop getting this version and fall back to the newest one not withdrawn.
    withdrawn: Option<bool>,
}

/// Changes a version's notes, or withdraws it (a bad release) and brings it back.
async fn update_version(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path((id, version_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<VersionChange>,
) -> ApiResult<StatusCode> {
    let notes = body.notes.as_deref().map(version_notes).transpose()?;
    let changed = sqlx::query(
        "UPDATE asset_versions v SET notes = coalesce($4, v.notes), \
         withdrawn_at = CASE WHEN $5::boolean IS NULL THEN v.withdrawn_at WHEN $5 THEN coalesce(v.withdrawn_at, now()) ELSE NULL END \
         FROM assets a WHERE v.id = $1 AND v.asset_id = $2 AND a.id = v.asset_id AND a.owner_id = $3",
    )
    .bind(version_id)
    .bind(id)
    .bind(user.id)
    .bind(&notes)
    .bind(body.withdrawn)
    .execute(&state.db)
    .await?
    .rows_affected();
    if changed == 0 {
        return Err(ApiError::NotFound);
    }
    sqlx::query("UPDATE assets SET updated_at = now() WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if let Some(withdrawn) = body.withdrawn {
        let action = if withdrawn {
            "asset.version_withdrawn"
        } else {
            "asset.version_restored"
        };
        audit(
            &state,
            Some(user.id),
            Some(ip),
            action,
            json!({ "asset_id": id, "version_id": version_id }),
        )
        .await;
    }
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
struct Assign {
    server_ids: Vec<Uuid>,
}

/// Replaces the servers that may run this asset. Only the caller's own servers.
async fn assign(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<Assign>,
) -> ApiResult<Json<Asset>> {
    let mut ids = body.server_ids;
    ids.sort();
    ids.dedup();
    if ids.len() > 1000 {
        return Err(ApiError::bad("invalid_servers", "too many servers"));
    }
    let mut tx = state.db.begin().await?;
    let owned: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM assets WHERE id = $1 AND owner_id = $2 FOR UPDATE")
            .bind(id)
            .bind(user.id)
            .fetch_optional(&mut *tx)
            .await?;
    if owned.is_none() {
        return Err(ApiError::NotFound);
    }
    let mine: i64 =
        sqlx::query_scalar("SELECT count(*) FROM servers WHERE owner_id = $1 AND id = ANY($2)")
            .bind(user.id)
            .bind(&ids)
            .fetch_one(&mut *tx)
            .await?;
    if mine != ids.len() as i64 {
        return Err(ApiError::bad(
            "invalid_servers",
            "you can only assign your own servers",
        ));
    }
    sqlx::query("DELETE FROM asset_servers WHERE asset_id = $1")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO asset_servers (asset_id, server_id) SELECT $1, unnest($2::uuid[])")
        .bind(id)
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(fetch(&state, user.id, id).await?))
}
