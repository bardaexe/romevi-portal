// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! ROME VI as a mod for people without the launcher: `romevi.dll`, the one file a player puts into a
//! game runtime's mods folder, and the feed that file installs ROME VI from. Both are the newest package
//! on the Release channel, and need no sign-in: the file knows of no account.

use axum::Json;
use axum::extract::State;
use axum::http::header::{self, HeaderValue};
use axum::response::Response;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use super::downloads::{LINK_LIFETIME, attachment};
use super::model::{ModFeed, ModRelease, ReleaseFile};
use super::{contents, store};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The file in the package, and its name in a mods folder.
const FIRST_DLL: &str = "mods/romevi.dll";
const FIRST_DLL_NAME: &str = "romevi.dll";
/// The largest one served, in bytes. It is about one megabyte.
const FIRST_DLL_MAX: u64 = 32 * 1024 * 1024;
/// A new one is given out within five minutes.
const FIRST_DLL_CACHED: HeaderValue = HeaderValue::from_static("public, max-age=300");

async fn newest(state: &AppState) -> ApiResult<ModRelease> {
    store::mod_release(&state.db)
        .await?
        .ok_or(ApiError::NotFound)
}

/// The newest package's signed manifest and a link to it; 404 while there is none. The link is the same
/// as `/downloads/{id}` gives: storage for ten minutes, or a path of this API.
pub async fn latest(State(state): State<AppState>) -> ApiResult<Json<ModFeed>> {
    let release = newest(&state).await?;
    let signed = state
        .storage
        .signed_get(&release.storage_key, LINK_LIFETIME)
        .await?;
    let through_here = || format!("/api/v1/downloads/{}/file", release.id);
    Ok(Json(ModFeed {
        url: signed.unwrap_or_else(through_here),
        manifest: release.manifest,
    }))
}

#[derive(Deserialize)]
struct Listed {
    files: Vec<ReleaseFile>,
}

/// The SHA-256 the manifest gives `path`.
fn listed(manifest: &str, path: &str) -> Option<String> {
    let payload = URL_SAFE_NO_PAD.decode(manifest.split('.').nth(1)?).ok()?;
    let listed: Listed = serde_json::from_slice(&payload).ok()?;
    let file = listed.files.into_iter().find(|file| file.path == path)?;
    Some(file.sha256)
}

/// `romevi.dll` of the newest package, under an address that stays: mod sites link to it. It is given
/// out only as the manifest says; 404 for a package without one.
pub async fn first_dll(State(state): State<AppState>) -> ApiResult<Response> {
    let release = newest(&state).await?;
    let sha256 = listed(&release.manifest, FIRST_DLL).ok_or(ApiError::NotFound)?;
    let key = &release.storage_key;
    let bytes = contents::entry(&state.storage, key, FIRST_DLL, FIRST_DLL_MAX).await?;
    if hex::encode(Sha256::digest(&bytes)) != sha256 {
        return Err(anyhow::anyhow!("{FIRST_DLL} of {key} is not as its manifest says").into());
    }
    let mut answer = attachment(FIRST_DLL_NAME, bytes)?;
    answer
        .headers_mut()
        .insert(header::CACHE_CONTROL, FIRST_DLL_CACHED);
    Ok(answer)
}
