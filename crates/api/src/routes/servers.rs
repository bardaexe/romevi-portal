//! The signed-in user's game servers and their license keys.
//!
//! A license key (`romevi_sk_…`) is what a ROME VI server runs with. It is shown once, when made
//! or rotated; the portal keeps only its SHA-256 and the first characters to recognise it by.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use crate::crypto;
use crate::error::{ApiError, ApiResult};
use crate::http::ClientIp;
use crate::routes::plans::{plan_for_update, within};
use crate::session::{self, Auth};
use crate::state::AppState;
use crate::validate;

pub const LICENSE_PREFIX: &str = "romevi_sk_";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(one).patch(update).delete(remove))
        .route("/{id}/license", post(rotate))
}

#[derive(Serialize, sqlx::FromRow)]
pub struct Server {
    pub id: Uuid,
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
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
}

const SELECT: &str = "SELECT s.id, s.name, s.description, s.tags, s.listed, s.license_prefix, s.license_rotated_at, \
    s.upvotes, s.created_at, coalesce(l.expires_at > now(), false) AS online, host(l.address) AS address, l.port, \
    l.players, l.max_players, l.hostname, l.game_mode, l.version, l.started_at, l.heartbeat_at \
    FROM servers s LEFT JOIN server_leases l ON l.server_id = s.id";

async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Server>>> {
    Ok(Json(
        sqlx::query_as::<_, Server>(&format!("{SELECT} WHERE s.owner_id = $1 ORDER BY s.created_at"))
            .bind(user.id)
            .fetch_all(&state.db)
            .await?,
    ))
}

async fn fetch(state: &AppState, owner: Uuid, id: Uuid) -> ApiResult<Server> {
    sqlx::query_as::<_, Server>(&format!("{SELECT} WHERE s.id = $1 AND s.owner_id = $2"))
        .bind(id)
        .bind(owner)
        .fetch_optional(&state.db)
        .await?
        .ok_or(ApiError::NotFound)
}

async fn one(State(state): State<AppState>, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<Json<Server>> {
    Ok(Json(fetch(&state, user.id, id).await?))
}

#[derive(Deserialize)]
struct NewServer {
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    tags: Vec<String>,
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
    let name = validate::text(&body.name, "invalid_name", 1, 64)?;
    let description = validate::text(&body.description, "invalid_description", 0, 500)?;
    let tags = validate::tags(&body.tags)?;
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
        "INSERT INTO servers (id, owner_id, name, description, tags, listed, license_hash, license_prefix) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(user.id)
    .bind(&name)
    .bind(&description)
    .bind(&tags)
    .bind(body.listed)
    .bind(&hash[..])
    .bind(&prefix)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    session::audit(&state, Some(user.id), Some(ip), "server.created", json!({ "server_id": id })).await;
    Ok((StatusCode::CREATED, Json(WithLicense { server: fetch(&state, user.id, id).await?, license_key: key })))
}

#[derive(Deserialize)]
struct ServerPatch {
    name: Option<String>,
    description: Option<String>,
    tags: Option<Vec<String>>,
    listed: Option<bool>,
}

async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<ServerPatch>,
) -> ApiResult<Json<Server>> {
    let name = body.name.as_deref().map(|n| validate::text(n, "invalid_name", 1, 64)).transpose()?;
    let description = body.description.as_deref().map(|d| validate::text(d, "invalid_description", 0, 500)).transpose()?;
    let tags = body.tags.as_deref().map(validate::tags).transpose()?;
    let changed = sqlx::query(
        "UPDATE servers SET name = coalesce($3, name), description = coalesce($4, description), \
         tags = coalesce($5, tags), listed = coalesce($6, listed), updated_at = now() \
         WHERE id = $1 AND owner_id = $2",
    )
    .bind(id)
    .bind(user.id)
    .bind(name)
    .bind(description)
    .bind(tags)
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

async fn remove(State(state): State<AppState>, ip: ClientIp, Auth(user): Auth, Path(id): Path<Uuid>) -> ApiResult<StatusCode> {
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
    session::audit(&state, Some(user.id), Some(ip), "server.deleted", json!({ "server_id": id })).await;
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
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1").bind(id).execute(&mut *tx).await?;
    tx.commit().await?;
    state.server_list.invalidate().await;
    session::audit(&state, Some(user.id), Some(ip), "server.license_rotated", json!({ "server_id": id })).await;
    Ok(Json(WithLicense { server: fetch(&state, user.id, id).await?, license_key: key }))
}
