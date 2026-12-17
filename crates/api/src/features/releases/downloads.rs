// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The download handlers: open to the browser session and to the launcher's access token
//! (`MaybeViewer`), the dev channel to the developer role only.

use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::model::{HistoryQuery, Link, Release};
use super::{CHANNELS, store};
use crate::identity::{MaybeViewer, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// How long a download link works.
const LINK_LIFETIME: Duration = Duration::from_secs(600);

fn channels_for(user: &MaybeViewer) -> Vec<&'static str> {
    let developer = user
        .0
        .as_ref()
        .is_some_and(|user| user.has_role(role::DEVELOPER));
    CHANNELS
        .into_iter()
        .filter(|channel| *channel != "dev" || developer)
        .collect()
}

/// The newest release of each product on each channel and system the caller may see.
pub async fn latest(
    State(state): State<AppState>,
    user: MaybeViewer,
) -> ApiResult<Json<Vec<Release>>> {
    Ok(Json(store::latest(&state.db, &channels_for(&user)).await?))
}

pub async fn history(
    State(state): State<AppState>,
    user: MaybeViewer,
    Query(query): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<Release>>> {
    if !channels_for(&user).contains(&query.channel.as_str()) {
        return Err(ApiError::NotFound);
    }
    let found = store::history(
        &state.db,
        &query.product,
        &query.channel,
        query.platform.as_deref(),
    )
    .await?;
    Ok(Json(found))
}

async fn visible(state: &AppState, user: &MaybeViewer, id: Uuid) -> ApiResult<(String, String)> {
    store::file_of(&state.db, id, &channels_for(user))
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn link(
    State(state): State<AppState>,
    user: MaybeViewer,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Link>> {
    let (key, _) = visible(&state, &user, id).await?;
    let url = match state.storage.signed_get(&key, LINK_LIFETIME).await? {
        Some(url) => url,
        None => format!("/api/v1/downloads/{id}/file"),
    };
    Ok(Json(Link { url }))
}

/// The file through the API, when storage cannot sign URLs (development).
pub async fn file(
    State(state): State<AppState>,
    user: MaybeViewer,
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
