// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The telemetry handlers: the launcher's token request, and the game's batches.

use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::buffer::{
    self, Accepted, CONTENT_TYPE, MAX_BODY, MAX_PAYLOAD, TOKEN_AUDIENCE, TOKEN_SECONDS, TOKEN_TYPE,
    Telemetry,
};
use super::model::{TelemetryToken, TokenRequest};
use super::{store, wire};
use crate::identity::LauncherAuth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::{check, check_address};
use crate::state::AppState;

/// How early a batch's clock may say it was made, and how late.
const PAST_MS: i64 = 2 * 86_400_000;
const FUTURE_MS: i64 = 86_400_000;
/// Milliseconds in a second.
const MS_PER_SECOND: i64 = 1000;
/// When a deleted player's telemetry is deleted again, for batches still in flight.
const DELETE_AGAIN_AFTER: Duration = Duration::from_secs(600);
/// Tries after the first when deleting a player's telemetry fails.
const DELETE_RETRIES: u64 = 3;
/// The wait before a retry, times the retry's number.
const RETRY_STEP_SECONDS: u64 = 5;

fn enabled(state: &AppState) -> ApiResult<&Telemetry> {
    state.telemetry.as_ref().ok_or_else(|| {
        ApiError::Disabled(
            "telemetry_disabled",
            "telemetry is turned off on this portal".into(),
        )
    })
}

/// A telemetry token for the signed-in player on `server`.
pub async fn token(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<TokenRequest>,
) -> ApiResult<Json<TelemetryToken>> {
    enabled(&state)?;
    check_address(&state.limits.oauth, ip.0)?;
    if !store::server_exists(&state.db, body.server).await? {
        return Err(ApiError::bad("unknown_server", "no server has this id"));
    }
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let token = state.signer.sign_as(
        TOKEN_TYPE,
        &json!({
            "iss": state.config.link(""),
            "aud": TOKEN_AUDIENCE,
            "sub": user.id,
            "srv": body.server,
            "iat": now,
            "exp": now + TOKEN_SECONDS,
        }),
    );
    Ok(Json(TelemetryToken {
        token,
        expires_in: TOKEN_SECONDS,
        url: state.config.api_link("/api/v1/telemetry/batches"),
    }))
}

/// The player and server a telemetry token speaks for.
fn holder(state: &AppState, headers: &HeaderMap) -> ApiResult<(Uuid, Uuid)> {
    let invalid = || ApiError::denied("invalid_token", "a live telemetry token is required");
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|header| header.to_str().ok())
        .and_then(|header| header.strip_prefix("Bearer "))
        .map(str::trim)
        .ok_or_else(invalid)?;
    let claims = state.signer.verify(token, TOKEN_TYPE).ok_or_else(invalid)?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let uuid = |value: &Value| value.as_str().and_then(|text| text.parse::<Uuid>().ok());
    if claims["aud"] != TOKEN_AUDIENCE
        || claims["iss"].as_str() != Some(state.config.link("").as_str())
        || claims["exp"].as_i64().is_none_or(|exp| exp <= now)
    {
        return Err(invalid());
    }
    match (uuid(&claims["sub"]), uuid(&claims["srv"])) {
        (Some(account), Some(server)) => Ok((account, server)),
        _ => Err(invalid()),
    }
}

/// One batch from a player's game: checked, buffered, answered at once.
pub async fn ingest(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let telemetry = enabled(&state)?;
    let (account, server) = holder(&state, &headers)?;
    check(&state.limits.telemetry, &account)?;
    let body = body.map_err(|error| {
        if error.status() == StatusCode::PAYLOAD_TOO_LARGE {
            ApiError::TooLarge
        } else {
            ApiError::bad("bad_batch", "the body could not be read")
        }
    })?;
    if body.len() > MAX_BODY {
        return Err(ApiError::TooLarge);
    }
    let content_type = headers
        .get(header::CONTENT_TYPE)
        .and_then(|header| header.to_str().ok())
        .unwrap_or("");
    if content_type != CONTENT_TYPE {
        return Err(ApiError::bad(
            "bad_content_type",
            format!("send a batch as {CONTENT_TYPE}"),
        ));
    }
    let batch = tokio::task::spawn_blocking(move || {
        wire::decompress(&body, MAX_PAYLOAD).and_then(|bytes| wire::parse(&bytes))
    })
    .await
    .map_err(|error| ApiError::Internal(error.into()))?
    .map_err(|error| match error.code {
        "too_large" => ApiError::TooLarge,
        code => ApiError::BadRequest(code, error.message),
    })?;
    if batch.header.server != server {
        return Err(ApiError::refused(
            "wrong_server",
            "the batch names another server than its token",
        ));
    }
    let now = OffsetDateTime::now_utc().unix_timestamp() * MS_PER_SECOND;
    let base = i64::try_from(batch.header.base_unix_ms).unwrap_or(i64::MAX);
    if base < now - PAST_MS || base > now + FUTURE_MS {
        return Err(ApiError::bad(
            "bad_time",
            "base_unix_ms is more than two days ago or a day ahead",
        ));
    }
    let records = batch.records.len();
    let duplicate = telemetry.accept(account, batch) == Accepted::Duplicate;
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({ "accepted": records, "duplicate": duplicate })),
    ))
}

/// After an account is deleted: its telemetry goes from this instance's buffer and the bucket,
/// in the background, and once more ten minutes later for files another instance was writing
/// at that moment.
pub fn account_deleted(state: &AppState, account: Uuid) {
    let Some(telemetry) = state.telemetry.clone() else {
        return;
    };
    tokio::spawn(async move {
        for wait in [Duration::ZERO, DELETE_AGAIN_AFTER] {
            tokio::time::sleep(wait).await;
            if let Err(error) = forget(&telemetry, account).await {
                tracing::warn!(error = %error, %account, "could not delete a player's telemetry");
            }
        }
    });
}

async fn forget(telemetry: &Telemetry, account: Uuid) -> anyhow::Result<()> {
    let mut tries = 0;
    loop {
        match telemetry.forget_account(account).await {
            Ok(files) => {
                if files > 0 {
                    tracing::info!(%account, files, prefix = buffer::prefix(account), "deleted a player's telemetry");
                }
                return Ok(());
            }
            Err(error) if tries < DELETE_RETRIES => {
                tries += 1;
                tracing::warn!(error = %error, "deleting a player's telemetry failed; trying again");
                tokio::time::sleep(Duration::from_secs(RETRY_STEP_SECONDS * tries)).await;
            }
            Err(error) => return Err(error),
        }
    }
}
