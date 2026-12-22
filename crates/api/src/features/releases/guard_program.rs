// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The anti-cheat's program, for the launcher only. It is published like any release, but it is no
//! download for people: no list, link, file or manifest of `/downloads` knows it (`store`), and the
//! launcher gets the newest one here, with its own sign-in.

use axum::Json;
use axum::extract::State;
use axum::response::Response;

use super::downloads::{LINK_LIFETIME, attachment};
use super::model::{GuardProgram, GuardRelease};
use super::store;
use crate::identity::LauncherAuth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// Where the file is read when storage cannot sign links (development).
const FILE_PATH: &str = "/api/v1/launcher/guard/program/file";

async fn newest(state: &AppState) -> ApiResult<Option<GuardRelease>> {
    Ok(store::guard_program(&state.db).await?)
}

/// The newest program and a link to it; null while none is published.
pub async fn latest(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
) -> ApiResult<Json<Option<GuardProgram>>> {
    check(&state.limits.guard, &user.id)?;
    let Some(release) = newest(&state).await? else {
        return Ok(Json(None));
    };
    let signed = state
        .storage
        .signed_get(&release.storage_key, LINK_LIFETIME)
        .await?;
    Ok(Json(Some(GuardProgram {
        version: release.version,
        file_name: release.file_name,
        size: release.size,
        sha256: release.sha256,
        url: signed.unwrap_or_else(|| FILE_PATH.into()),
    })))
}

/// The file through the API.
pub async fn file(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
) -> ApiResult<Response> {
    check(&state.limits.guard, &user.id)?;
    let release = newest(&state).await?.ok_or(ApiError::NotFound)?;
    let bytes = state.storage.get(&release.storage_key).await?;
    attachment(&release.file_name, bytes)
}
