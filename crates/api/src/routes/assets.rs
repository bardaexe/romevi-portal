//! Assets: a user's scripts, obfuscated and encrypted by the portal, that only the servers they
//! pick can run.
//!
//! Each upload becomes a version. Its package is encrypted with a fresh data key
//! (XChaCha20-Poly1305); the data key is stored sealed with the portal's master key, and handed
//! to a game server only sealed to a key that server process made (see `routes::game`). Storage
//! holds only ciphertext.

use axum::extract::{DefaultBodyLimit, Multipart, Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{is_unique, ApiError, ApiResult};
use crate::http::ClientIp;
use crate::limits::check;
use crate::package::{self, FileEntry};
use crate::routes::game::{key_context, package_context};
use crate::routes::plans::{plan_for_update, plan_of, within};
use crate::session::{self, Auth};
use crate::state::AppState;
use crate::validate;

/// Uploads above this never reach the handler, whatever the plan.
pub const UPLOAD_CAP: usize = 64 * 1024 * 1024;
/// Versions kept per asset; older ones are deleted.
const KEEP_VERSIONS: i64 = 10;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).delete(remove))
        .route("/{id}/versions", post(upload).layer(DefaultBodyLimit::max(UPLOAD_CAP)))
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
    (SELECT max(version) FROM asset_versions v WHERE v.asset_id = a.id) AS latest_version, \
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

async fn one(State(state): State<AppState>, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<Json<AssetDetail>> {
    let asset = fetch(&state, user.id, id).await?;
    let versions = sqlx::query_as::<_, Version>(
        "SELECT id, version, size, encode(sha256, 'hex') AS sha256, files, created_at FROM asset_versions \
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
    session::audit(&state, Some(user.id), Some(ip), "asset.created", json!({ "asset_id": id })).await;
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
    let changed = sqlx::query("UPDATE assets SET description = $3, updated_at = now() WHERE id = $1 AND owner_id = $2")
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

async fn remove(State(state): State<AppState>, ip: ClientIp, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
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
    session::audit(&state, Some(user.id), Some(ip), "asset.deleted", json!({ "asset_id": id })).await;
    Ok(StatusCode::NO_CONTENT)
}

/// Reads the `file` field, stopping as soon as it passes `max` bytes.
async fn read_upload(mut multipart: Multipart, max: u64) -> ApiResult<Vec<u8>> {
    while let Some(mut field) = multipart.next_field().await.map_err(|e| ApiError::bad("invalid_upload", e.body_text()))? {
        if field.name() != Some("file") {
            continue;
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = field.chunk().await.map_err(|e| ApiError::bad("invalid_upload", e.body_text()))? {
            if (bytes.len() + chunk.len()) as u64 > max {
                return Err(ApiError::PlanLimit(format!(
                    "your plan allows uploads up to {} MB",
                    max / (1024 * 1024)
                )));
            }
            bytes.extend_from_slice(&chunk);
        }
        return Ok(bytes);
    }
    Err(ApiError::bad("invalid_upload", "send the zip as the multipart field `file`"))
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
    let max = plan.max_asset_bytes.map_or(UPLOAD_CAP as u64, |m| (m.max(0) as u64).min(UPLOAD_CAP as u64));
    let bytes = read_upload(multipart, max).await?;

    let seed: u64 = u64::from_le_bytes(crypto::random_bytes::<8>());
    let packaged = tokio::task::spawn_blocking(move || package::package(&bytes, seed))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|e| ApiError::bad("invalid_package", e.to_string()))?;

    let version_id = Uuid::now_v7();
    let data_key = zeroize::Zeroizing::new(crypto::random_bytes::<32>());
    let digest = crypto::sha256(&packaged.zip);
    let size = packaged.zip.len() as i64;
    let sealed_package = crypto::seal(&data_key, &packaged.zip, package_context(version_id).as_bytes());
    let wrapped_key = crypto::seal(&state.config.master_key, data_key.as_ref(), key_context(version_id).as_bytes());
    let storage_key = format!("assets/{id}/{version_id}.lmpkg");
    state.storage.put(&storage_key, sealed_package).await?;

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
            "INSERT INTO asset_versions (id, asset_id, version, storage_key, size, sha256, wrapped_key, files) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
        )
        .bind(version_id)
        .bind(id)
        .bind(version)
        .bind(&storage_key)
        .bind(size)
        .bind(&digest[..])
        .bind(&wrapped_key)
        .bind(sqlx::types::Json(&packaged.files))
        .execute(&mut *tx)
        .await?;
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
    session::audit(&state, Some(user.id), Some(ip), "asset.uploaded", json!({ "asset_id": id, "version": version })).await;
    Ok((StatusCode::CREATED, Json(Uploaded { version_id, version, files: packaged.files })))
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
    let owned: Option<Uuid> = sqlx::query_scalar("SELECT id FROM assets WHERE id = $1 AND owner_id = $2 FOR UPDATE")
        .bind(id)
        .bind(user.id)
        .fetch_optional(&mut *tx)
        .await?;
    if owned.is_none() {
        return Err(ApiError::NotFound);
    }
    let mine: i64 = sqlx::query_scalar("SELECT count(*) FROM servers WHERE owner_id = $1 AND id = ANY($2)")
        .bind(user.id)
        .bind(&ids)
        .fetch_one(&mut *tx)
        .await?;
    if mine != ids.len() as i64 {
        return Err(ApiError::bad("invalid_servers", "you can only assign your own servers"));
    }
    sqlx::query("DELETE FROM asset_servers WHERE asset_id = $1").bind(id).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO asset_servers (asset_id, server_id) SELECT $1, unnest($2::uuid[])")
        .bind(id)
        .bind(&ids)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(fetch(&state, user.id, id).await?))
}
