// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The download handlers: open to the browser session and to the launcher's access token
//! (`MaybeViewer`), and to a game server's license key, read as the account that owns the server.
//! The dev channel is for the developer role only.

use std::time::Duration;

use axum::Json;
use axum::extract::{FromRequestParts, Path, Query, State};
use axum::http::header::{self, HeaderValue};
use axum::http::request::Parts;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use super::model::{HistoryQuery, LatestQuery, Link, Release};
use super::{CHANNELS, DEV_CHANNEL, store};
use crate::identity::{License, MaybeViewer, license, role, user};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// How long a download link works.
pub(super) const LINK_LIFETIME: Duration = Duration::from_secs(600);

/// Who reads the downloads: the browser session or the launcher's token ([`MaybeViewer`]), or a
/// game server by its license key (`Authorization: License …`), which reads as the account that
/// owns the server. A key that is unknown or rotated is refused (`401 license_invalid`), as on the
/// game API, rather than read as no one: the server is told its key no longer works.
pub struct Reader {
    /// The account has the developer role, so it sees the Dev channel.
    developer: bool,
    /// A game server, by its license key.
    licensed: bool,
}

impl FromRequestParts<AppState> for Reader {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        if license::carried(parts) {
            let server_license = License::checked(parts, state, &state.limits.game).await?;
            let owner = user::enabled(&state.db, server_license.owner_id).await?;
            return Ok(Reader {
                developer: owner.is_some_and(|owner| owner.has_role(role::DEVELOPER)),
                licensed: true,
            });
        }
        let MaybeViewer(viewer) = MaybeViewer::from_request_parts(parts, state).await?;
        Ok(Reader {
            developer: viewer.is_some_and(|viewer| viewer.has_role(role::DEVELOPER)),
            licensed: false,
        })
    }
}

impl Reader {
    /// The channels this reader sees.
    pub(super) fn channels(&self) -> Vec<&'static str> {
        CHANNELS
            .into_iter()
            .filter(|channel| *channel != DEV_CHANNEL || self.developer)
            .collect()
    }

    /// The channel asked for by name, when this reader may see it: `403 developer_only` for Dev
    /// without the developer role, so a game server can tell its owner why.
    fn channel(&self, asked: &str) -> ApiResult<&'static str> {
        let Some(channel) = CHANNELS.into_iter().find(|channel| *channel == asked) else {
            return Err(ApiError::bad(
                "invalid_channel",
                "the channels are release and dev",
            ));
        };
        if channel == DEV_CHANNEL && !self.developer {
            let message = if self.licensed {
                "the Dev channel is for developers: the account that owns this license key does not have the developer role"
            } else {
                "the Dev channel is for accounts with the developer role"
            };
            return Err(ApiError::refused("developer_only", message));
        }
        Ok(channel)
    }
}

/// The newest release of each product on each channel and system the caller may see, or on the
/// one channel asked for (`?channel=dev`).
pub async fn latest(
    State(state): State<AppState>,
    reader: Reader,
    Query(query): Query<LatestQuery>,
) -> ApiResult<Json<Vec<Release>>> {
    let channels = match query.channel.as_deref() {
        None => reader.channels(),
        Some(asked) => vec![reader.channel(asked)?],
    };
    Ok(Json(store::latest(&state.db, &channels).await?))
}

pub async fn history(
    State(state): State<AppState>,
    reader: Reader,
    Query(query): Query<HistoryQuery>,
) -> ApiResult<Json<Vec<Release>>> {
    if !reader.channels().contains(&query.channel.as_str()) {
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

async fn visible(state: &AppState, reader: &Reader, id: Uuid) -> ApiResult<(String, String)> {
    store::file_of(&state.db, id, &reader.channels())
        .await?
        .ok_or(ApiError::NotFound)
}

pub async fn link(
    State(state): State<AppState>,
    reader: Reader,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Link>> {
    let (key, _) = visible(&state, &reader, id).await?;
    let url = match state.storage.signed_get(&key, LINK_LIFETIME).await? {
        Some(url) => url,
        None => format!("/api/v1/downloads/{id}/file"),
    };
    Ok(Json(Link { url }))
}

/// The file through the API, when storage cannot sign URLs (development).
pub async fn file(
    State(state): State<AppState>,
    reader: Reader,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let (key, file_name) = visible(&state, &reader, id).await?;
    let bytes = state.storage.get(&key).await?;
    attachment(&file_name, bytes)
}

/// The answer that is a file to save under `file_name`.
pub(super) fn attachment(file_name: &str, bytes: impl IntoResponse) -> ApiResult<Response> {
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
