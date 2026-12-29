// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The owner's server handlers: list, create, change, delete, rotate the license.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::model::{Changes, NewServer, Server, ServerPatch, WithLicense};
use super::{page, store};
use crate::features::listing;
use crate::features::quotas::{SERVERS_PER_ACCOUNT, lock_account, within};
use crate::identity::{Auth, audit, license, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::validate;
use crate::state::AppState;

/// The most characters in a server's name.
const NAME_MAX: usize = 64;
/// The most characters in a server's description.
const DESCRIPTION_MAX: usize = 500;

/// The owner's server, with its picture addresses; 404 when it is not theirs.
pub async fn fetch(state: &AppState, owner: Uuid, id: Uuid) -> ApiResult<Server> {
    store::one(&state.db, owner, id)
        .await?
        .map(Server::with_urls)
        .ok_or(ApiError::NotFound)
}

pub async fn list(State(state): State<AppState>, Auth(user): Auth) -> ApiResult<Json<Vec<Server>>> {
    let servers = store::owned(&state.db, user.id).await?;
    Ok(Json(servers.into_iter().map(Server::with_urls).collect()))
}

pub async fn one(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Server>> {
    Ok(Json(fetch(&state, user.id, id).await?))
}

pub async fn create(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(body): Json<NewServer>,
) -> ApiResult<(StatusCode, Json<WithLicense>)> {
    user.require_trusted()?;
    if body.project_test {
        user.require_role(role::DEVELOPER)?;
    }
    let name = validate::shown(&body.name, "invalid_name", 1, NAME_MAX)?;
    let (key, hash, prefix) = license::new_key();
    let id = Uuid::now_v7();
    let mut tx = state.db.begin().await?;
    lock_account(&mut tx, user.id).await?;
    within(
        SERVERS_PER_ACCOUNT,
        store::count_owned(&mut tx, user.id).await?,
        "servers",
    )?;
    let new = store::NewServer {
        id,
        owner: user.id,
        name: &name,
        listed: body.listed && !body.project_test,
        project_test: body.project_test,
        license_hash: &hash,
        license_prefix: &prefix,
    };
    store::insert(&mut tx, new).await?;
    tx.commit().await?;
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "server.created",
        json!({ "server_id": id, "project_test": body.project_test }),
    )
    .await;
    let server = fetch(&state, user.id, id).await?;
    let answer = WithLicense {
        server,
        license_key: key,
    };
    Ok((StatusCode::CREATED, Json(answer)))
}

/// The patch, checked, in the order its fields are listed.
fn changes(body: ServerPatch) -> ApiResult<Changes> {
    if body.project_test.is_some() {
        return Err(ApiError::bad(
            "project_test_fixed",
            "a project test server is chosen when it is made and never changed",
        ));
    }
    let name = body.name.as_deref();
    let name = name
        .map(|name| validate::shown(name, "invalid_name", 1, NAME_MAX))
        .transpose()?;
    let description = body.description.as_deref();
    let description = description
        .map(|description| validate::shown(description, "invalid_description", 0, DESCRIPTION_MAX))
        .transpose()?;
    let tags = body.tags.as_deref().map(validate::tags).transpose()?;
    let region = body.region.as_deref().map(page::region).transpose()?;
    let details = match body.details.as_deref().map(page::details).transpose()? {
        Some(details) => Some(serde_json::to_value(details).map_err(anyhow::Error::from)?),
        None => None,
    };
    let listed = body.listed;
    Ok(Changes {
        name,
        description,
        tags,
        region,
        details,
        listed,
    })
}

pub async fn update(
    State(state): State<AppState>,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    Json(body): Json<ServerPatch>,
) -> ApiResult<Json<Server>> {
    let changes = changes(body)?;
    if !store::update(&state.db, user.id, id, changes).await? {
        return Err(ApiError::NotFound);
    }
    listing::changed(&state).await;
    Ok(Json(fetch(&state, user.id, id).await?))
}

pub async fn remove(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    if !store::delete(&state.db, user.id, id).await? {
        return Err(ApiError::NotFound);
    }
    // Its key stops at once here; the other instances hear of it from the database.
    state.licenses.forget_server(id);
    state.panel.forget(id);
    listing::changed(&state).await;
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
pub async fn rotate(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<WithLicense>> {
    let (key, hash, prefix) = license::new_key();
    if !store::rotate_license(&state.db, user.id, id, &hash, &prefix).await? {
        return Err(ApiError::NotFound);
    }
    // The old key stops at once here; the other instances hear of it from the database.
    state.licenses.forget_server(id);
    state.panel.forget(id);
    listing::changed(&state).await;
    let detail = json!({ "server_id": id });
    audit(
        &state,
        Some(user.id),
        Some(ip),
        "server.license_rotated",
        detail,
    )
    .await;
    let server = fetch(&state, user.id, id).await?;
    Ok(Json(WithLicense {
        server,
        license_key: key,
    }))
}
