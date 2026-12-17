// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reading a file someone uploads as multipart form data.

use axum::extract::Multipart;
use axum::http::StatusCode;
use bytes::Bytes;

use crate::platform::error::{ApiError, ApiResult};

fn cut_off() -> ApiError {
    ApiError::bad("invalid_upload", "the upload was cut off; try again")
}

/// The form's field `name`, read whole (the last one when sent twice). 413 past the route's body
/// limit; `missing` when the form has no such field.
pub async fn field(mut form: Multipart, name: &str, missing: &'static str) -> ApiResult<Bytes> {
    let mut file = None;
    while let Some(field) = form.next_field().await.map_err(|_| cut_off())? {
        if field.name() == Some(name) {
            let bytes = field.bytes().await.map_err(|error| match error.status() {
                StatusCode::PAYLOAD_TOO_LARGE => ApiError::TooLarge,
                _ => cut_off(),
            })?;
            file = Some(bytes);
        }
    }
    file.ok_or_else(|| ApiError::bad("invalid_upload", missing))
}
