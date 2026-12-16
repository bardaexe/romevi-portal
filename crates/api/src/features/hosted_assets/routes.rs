// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The asset handlers a game server calls.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::header::{self, HeaderValue};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::store::{self, AssignedAsset};
use crate::features::hosting::{instance_header, require_lease};
use crate::identity::License;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// How long a download link works.
const LINK_LIFETIME: std::time::Duration = std::time::Duration::from_secs(300);

pub async fn assets(
    State(state): State<AppState>,
    license: License,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<AssignedAsset>>> {
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    Ok(Json(store::assigned(&state.db, license.server_id).await?))
}

/// The package: a redirect to a short-lived storage URL, or the bytes.
pub async fn asset_package(
    State(state): State<AppState>,
    license: License,
    headers: HeaderMap,
    Path(version_id): Path<Uuid>,
) -> ApiResult<Response> {
    require_lease(&state, license.server_id, instance_header(&headers)?).await?;
    let storage_key = store::assigned_version(&state.db, license.server_id, version_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    let link = state
        .storage
        .signed_get(&storage_key, LINK_LIFETIME)
        .await?;
    if let Some(url) = link {
        let mut response = StatusCode::FOUND.into_response();
        let location = HeaderValue::from_str(&url).map_err(anyhow::Error::from)?;
        response.headers_mut().insert(header::LOCATION, location);
        return Ok(response);
    }
    let bytes = state.storage.get(&storage_key).await?;
    let content_type = HeaderValue::from_static("application/octet-stream");
    Ok(([(header::CONTENT_TYPE, content_type)], bytes).into_response())
}
