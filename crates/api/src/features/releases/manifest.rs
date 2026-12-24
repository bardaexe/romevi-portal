// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A release's signed manifest: which build it is, its package's size and SHA-256, and the files
//! the package holds with theirs. A compact JWS (RFC 7515), `alg` EdDSA and `typ`
//! [`MANIFEST_TYPE`], signed with the release key (`platform::release_key`). It is signed once,
//! when the release is registered, and kept as it is: a release changed in the database later no
//! longer matches it.

use axum::Json;
use axum::extract::{Path, State};
use serde_json::{Value, json};
use uuid::Uuid;

use super::downloads::Reader;
use super::model::{ManifestAnswer, NewRelease};
use super::{contents, store};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The manifest's `typ`, so it is never taken for another statement of the portal's.
const MANIFEST_TYPE: &str = "romevi-release-manifest+jws";
/// The form of the manifest's payload; a change old launchers cannot read raises it.
const MANIFEST_FORMAT: u32 = 1;

/// A release's manifest, signed.
pub struct Signed {
    pub text: String,
    /// It names every file of the package.
    pub lists_files: bool,
}

/// The manifest of a release being registered; None while the portal has no release key.
pub async fn signed(state: &AppState, release: &NewRelease, sha256: &[u8]) -> Option<Signed> {
    let key = state.config.release_key.as_ref()?;
    // None: the package does not list its files.
    let files = contents::of_release(&state.storage, release).await;
    let payload = json!({
        "format": MANIFEST_FORMAT,
        "product": release.product,
        "channel": release.channel,
        "platform": release.platform,
        "version": release.version.trim(),
        "package": {
            "name": release.file_name.trim(),
            "size": release.size,
            "sha256": hex::encode(sha256),
        },
        "files": files,
    });
    Some(Signed {
        text: key.sign(MANIFEST_TYPE, &payload),
        lists_files: files.is_some(),
    })
}

/// The manifest of a release the caller may see (`404` for another); null when it was registered
/// without a release key.
pub async fn of_release(
    State(state): State<AppState>,
    reader: Reader,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ManifestAnswer>> {
    let manifest = store::manifest_of(&state.db, id, &reader.channels())
        .await?
        .ok_or(ApiError::NotFound)?;
    Ok(Json(ManifestAnswer { manifest }))
}

/// The key manifests are signed with, as a key set (RFC 7517); empty while there is none.
pub async fn keys(State(state): State<AppState>) -> Json<Value> {
    Json(match &state.config.release_key {
        Some(key) => key.jwks(),
        None => json!({ "keys": [] }),
    })
}
