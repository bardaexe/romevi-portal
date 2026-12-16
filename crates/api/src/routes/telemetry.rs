// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Player telemetry (`crate::telemetry`, `docs/telemetry.md`).
//!
//! - `POST /launcher/telemetry {server}` (launcher access token) → a telemetry token for the
//!   signed-in player on one server: Ed25519-signed by the portal, an hour long, good for
//!   nothing but sending that player's telemetry. The launcher hands it to the game it started.
//! - `POST /telemetry/batches` (`Authorization: Bearer <telemetry token>`, a zstd-compressed
//!   batch) → `202`. Checked and buffered; never waits on storage.
//!
//! Without the `TELEMETRY_S3_*` configuration both answer `503 telemetry_disabled`.

use std::time::Duration;

use axum::body::Bytes;
use axum::extract::rejection::BytesRejection;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap};
use axum::routing::post;
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::identity::LauncherAuth;
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::platform::limits::check;
use crate::state::AppState;
use crate::telemetry::{
    self, Accepted, CONTENT_TYPE, MAX_BODY, MAX_PAYLOAD, TOKEN_AUDIENCE, TOKEN_SECONDS, TOKEN_TYPE,
    Telemetry, wire,
};

pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/batches",
        // Room for the body itself; its own limit is checked with a clear answer.
        post(ingest).layer(DefaultBodyLimit::max(MAX_BODY + 1)),
    )
}

/// The launcher's route, under `/launcher`.
pub fn launcher_routes() -> Router<AppState> {
    Router::new().route("/telemetry", post(token))
}

/// How early a batch's clock may say it was made, and how late.
const PAST_MS: i64 = 2 * 86_400_000;
const FUTURE_MS: i64 = 86_400_000;

fn enabled(state: &AppState) -> ApiResult<&Telemetry> {
    state.telemetry.as_ref().ok_or_else(|| {
        ApiError::Disabled(
            "telemetry_disabled",
            "telemetry is turned off on this portal".into(),
        )
    })
}

#[derive(Deserialize)]
struct TokenRequest {
    /// The game server's portal id.
    server: Uuid,
}

#[derive(Serialize)]
struct TelemetryToken {
    token: String,
    expires_in: i64,
    /// Where the game sends batches.
    url: String,
}

/// A telemetry token for the signed-in player on `server`.
async fn token(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    ip: ClientIp,
    Json(body): Json<TokenRequest>,
) -> ApiResult<Json<TelemetryToken>> {
    enabled(&state)?;
    check(&state.limits.oauth, &ip.0)?;
    let known: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM servers WHERE id = $1)")
        .bind(body.server)
        .fetch_one(&state.db)
        .await?;
    if !known {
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
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .map(str::trim)
        .ok_or_else(invalid)?;
    let claims = state.signer.verify(token, TOKEN_TYPE).ok_or_else(invalid)?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let uuid = |v: &Value| v.as_str().and_then(|s| s.parse::<Uuid>().ok());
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
async fn ingest(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> ApiResult<(StatusCode, Json<Value>)> {
    let telemetry = enabled(&state)?;
    let (account, server) = holder(&state, &headers)?;
    check(&state.limits.telemetry, &account)?;
    let body = body.map_err(|e| {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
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
        .and_then(|v| v.to_str().ok())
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
    .map_err(|e| ApiError::Internal(e.into()))?
    .map_err(|e| match e.code {
        "too_large" => ApiError::TooLarge,
        code => ApiError::BadRequest(code, e.message),
    })?;
    if batch.header.server != server {
        return Err(ApiError::refused(
            "wrong_server",
            "the batch names another server than its token",
        ));
    }
    let now = OffsetDateTime::now_utc().unix_timestamp() * 1000;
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
        for wait in [Duration::ZERO, Duration::from_secs(600)] {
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
                    tracing::info!(%account, files, prefix = telemetry::prefix(account), "deleted a player's telemetry");
                }
                return Ok(());
            }
            Err(error) if tries < 3 => {
                tries += 1;
                tracing::warn!(error = %error, "deleting a player's telemetry failed; trying again");
                tokio::time::sleep(Duration::from_secs(5 * tries)).await;
            }
            Err(error) => return Err(error),
        }
    }
}
