// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! A new version: the upload is read within the plan's size, packaged ([`super::package`]),
//! stored, then numbered.

use axum::Json;
use axum::extract::{Multipart, Path, State};
use axum::http::StatusCode;
use serde_json::json;
use uuid::Uuid;

use super::model::Uploaded;
use super::routes::{delete_later, fetch};
use super::{UPLOAD_CAP, package, store};
use crate::features::plans::plan_of;
use crate::identity::{Auth, audit};
use crate::platform::crypto;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::state::AppState;

/// Versions kept per asset; older ones are deleted.
const KEEP_VERSIONS: i32 = 10;
/// The most characters in a version name.
const VERSION_NAME_MAX: usize = 32;
/// The most characters in a version's notes.
const NOTES_MAX: usize = 5000;
/// The most bytes in the upload's text fields (`version`, `notes`).
const TEXT_FIELD_MAX: usize = 32 * 1024;
/// Bytes in a megabyte, for the plan's upload limit.
const BYTES_PER_MB: u64 = 1024 * 1024;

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
    if text.chars().count() > VERSION_NAME_MAX
        || !text
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || ".-+_".contains(character))
    {
        return Err(ApiError::bad(
            "invalid_version",
            format!(
                "a version name is up to {VERSION_NAME_MAX} letters, digits, dots, dashes, plus signs or underscores"
            ),
        ));
    }
    Ok(Some(text.to_owned()))
}

pub fn version_notes(text: &str) -> ApiResult<String> {
    let text = text.trim();
    if text.chars().count() > NOTES_MAX {
        return Err(ApiError::bad(
            "invalid_notes",
            format!("notes are up to {NOTES_MAX} characters"),
        ));
    }
    Ok(text.to_owned())
}

fn bad_upload(error: axum::extract::multipart::MultipartError) -> ApiError {
    ApiError::bad("invalid_upload", error.body_text())
}

/// The `file` field's bytes, stopping as soon as they pass `max`.
async fn read_file(mut field: axum::extract::multipart::Field<'_>, max: u64) -> ApiResult<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = field.chunk().await.map_err(bad_upload)? {
        if (bytes.len() + chunk.len()) as u64 > max {
            return Err(ApiError::PlanLimit(format!(
                "your plan allows uploads up to {} MB",
                max / BYTES_PER_MB
            )));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

/// Reads the `file` field (stopping as soon as it passes `max` bytes) and the optional
/// `version` and `notes` fields, in any order.
async fn read_upload(mut multipart: Multipart, max: u64) -> ApiResult<Upload> {
    let mut zip = None;
    let (mut label, mut notes) = (None, String::new());
    while let Some(field) = multipart.next_field().await.map_err(bad_upload)? {
        let name = field.name().unwrap_or_default().to_owned();
        match name.as_str() {
            "version" | "notes" => {
                let text = field.text().await.map_err(bad_upload)?;
                if text.len() > TEXT_FIELD_MAX {
                    return Err(ApiError::bad("invalid_upload", "that field is too long"));
                }
                if name == "version" {
                    label = version_label(&text)?;
                } else {
                    notes = version_notes(&text)?;
                }
            }
            "file" => zip = Some(read_file(field, max).await?),
            _ => {}
        }
    }
    let zip = zip.ok_or(ApiError::bad(
        "invalid_upload",
        "send the zip as the multipart field `file`",
    ))?;
    Ok(Upload { zip, label, notes })
}

/// The most this user may upload: their plan's limit, within [`UPLOAD_CAP`].
async fn max_upload(state: &AppState, user: Uuid) -> ApiResult<u64> {
    let plan = plan_of(&state.db, user).await?;
    Ok(plan.max_asset_bytes.map_or(UPLOAD_CAP as u64, |most| {
        (most.max(0) as u64).min(UPLOAD_CAP as u64)
    }))
}

pub async fn upload(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Path(id): Path<Uuid>,
    multipart: Multipart,
) -> ApiResult<(StatusCode, Json<Uploaded>)> {
    user.require_trusted()?;
    check(&state.limits.uploads, &user.id)?;
    fetch(&state, user.id, id).await?;
    let max = max_upload(&state, user.id).await?;
    let Upload { zip, label, notes } = read_upload(multipart, max).await?;
    let packaged = tokio::task::spawn_blocking(move || package::package(&zip))
        .await
        .map_err(anyhow::Error::from)?
        .map_err(|error| ApiError::bad("invalid_package", error.to_string()))?;
    let version_id = Uuid::now_v7();
    let digest = crypto::sha256(&packaged.zip);
    let size = packaged.zip.len() as i64;
    let storage_key = format!("assets/{id}/{version_id}.zip");
    state.storage.put(&storage_key, packaged.zip).await?;
    let new = store::NewVersion {
        id: version_id,
        asset: id,
        label: label.as_deref(),
        notes: &notes,
        storage_key: &storage_key,
        size,
        sha256: &digest,
        files: &packaged.files,
    };
    let inserted = async {
        let mut tx = state.db.begin().await?;
        // Lock the asset so concurrent uploads number their versions one after the other.
        if !store::lock(&mut tx, user.id, id).await? {
            return Err(ApiError::NotFound);
        }
        let numbered = store::insert_version(&mut tx, new, KEEP_VERSIONS).await?;
        tx.commit().await?;
        Ok::<_, ApiError>(numbered)
    }
    .await;
    let (version, old) =
        inserted.inspect_err(|_| delete_later(&state, vec![storage_key.clone()]))?;
    delete_later(&state, old);
    let detail = json!({ "asset_id": id, "version": version });
    audit(&state, Some(user.id), Some(ip), "asset.uploaded", detail).await;
    let files = packaged.files;
    Ok((
        StatusCode::CREATED,
        Json(Uploaded {
            version_id,
            version,
            files,
        }),
    ))
}
