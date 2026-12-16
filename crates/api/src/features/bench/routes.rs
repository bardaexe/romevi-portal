// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The benchmark handlers.

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use time::OffsetDateTime;
use uuid::Uuid;

use super::cache::{records, today};
use super::model::{Accepted, Mine};
use super::{ALL, MIN_ACCOUNT_DAYS, aggregate, payload, store};
use crate::identity::{Auth, LauncherAuth, MaybeAuth, User, audit, launcher_token, role};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// Who may share: not excluded, a confirmed email, an account old enough.
async fn check_account(state: &AppState, user: &User) -> ApiResult<()> {
    if store::excluded(&state.db, user.id).await? {
        return Err(ApiError::refused(
            "excluded",
            "this account's benchmark sessions are no longer accepted",
        ));
    }
    if !user.trusted() {
        return Err(ApiError::refused(
            "untrusted",
            "confirm your email to share sessions",
        ));
    }
    if OffsetDateTime::now_utc() - user.created_at < time::Duration::days(MIN_ACCOUNT_DAYS) {
        return Err(ApiError::refused(
            "account-age",
            format!("accounts can share sessions once they are {MIN_ACCOUNT_DAYS} days old"),
        ));
    }
    Ok(())
}

/// Checks the account, then the payload, and keeps it. Refusals carry the code the launcher
/// shows a reason for: a payload rule's code (400), `excluded`, `untrusted`, `account-age` or
/// `channel` (403), `duplicate` (409).
pub async fn submit(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<Accepted>)> {
    check(&state.limits.bench, &user.id)?;
    check_account(&state, &user).await?;
    let text = std::str::from_utf8(&body)
        .map_err(|_| ApiError::bad("not-json", "payload is not valid JSON"))?;
    let payload = payload::validate_text(text)
        .map_err(|refusal| ApiError::bad(refusal.code, refusal.detail))?;
    let channel = payload["ch"].as_str().unwrap_or_default().to_owned();
    let build = payload["b"].as_str().unwrap_or_default().to_owned();
    if channel == "dev" && !user.has_role(role::DEVELOPER) {
        return Err(ApiError::refused(
            "channel",
            "only developer accounts share Dev sessions",
        ));
    }
    let fps = payload["fps"]
        .is_object()
        .then(|| payload["fps"].to_string());
    if let Some(fps) = &fps
        && store::copied(&state.db, &channel, &build, fps, user.id).await?
    {
        return Err(ApiError::conflict(
            "duplicate",
            "another account already shared exactly these readings",
        ));
    }
    let key = payload::contribution_key(&payload);
    let contribution = store::Contribution {
        id: Uuid::now_v7(),
        user: user.id,
        key: &key,
        channel: &channel,
        build: &build,
        fps: fps.as_deref(),
        payload: &payload,
    };
    let (stored, inserted) = store::upsert(&state.db, contribution).await?;
    state.bench.invalidate().await;
    let build_records = records(&state, Some((&channel, &build))).await?;
    let (_, placement) = aggregate::build(&build_records, &ALL, today());
    let row = placement.get(&stored).cloned();
    let accepted = Accepted {
        id: stored,
        row,
        replaced: !inserted,
    };
    Ok((StatusCode::CREATED, Json(accepted)))
}

/// The aggregate. Public and cacheable; a developer's launcher (by its token) also sees Dev.
pub async fn published(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let developer = launcher_token::load(&headers, &state)
        .await?
        .is_some_and(|user| user.has_role(role::DEVELOPER));
    let served = state.bench.get(&state, developer).await?;
    let cache = if developer {
        "private, max-age=300"
    } else {
        "public, max-age=300"
    };
    let etag =
        HeaderValue::from_str(&served.etag).map_err(|error| ApiError::Internal(error.into()))?;
    let cache = HeaderValue::from_static(cache);
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|header| header.as_bytes() == served.etag.as_bytes())
    {
        let headers = [(header::ETAG, etag), (header::CACHE_CONTROL, cache)];
        return Ok((StatusCode::NOT_MODIFIED, headers).into_response());
    }
    let json = HeaderValue::from_static("application/json");
    let headers = [
        (header::CONTENT_TYPE, json),
        (header::ETAG, etag),
        (header::CACHE_CONTROL, cache),
    ];
    Ok((headers, served.body.clone()).into_response())
}

pub async fn schema() -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/schema+json"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        payload::SCHEMA,
    )
        .into_response()
}

/// The signed-in account from the browser session or the launcher's token.
async fn either(state: &AppState, browser: Option<User>, headers: &HeaderMap) -> ApiResult<User> {
    match browser {
        Some(user) => Ok(user),
        None => launcher_token::load(headers, state)
            .await?
            .ok_or(ApiError::Unauthorized),
    }
}

/// What this account has shared, newest first.
pub async fn mine(
    State(state): State<AppState>,
    MaybeAuth(browser): MaybeAuth,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Mine>>> {
    let user = either(&state, browser, &headers).await?;
    Ok(Json(store::mine(&state.db, user.id).await?))
}

/// Removes everything this account shared; the aggregate drops it at its next rebuild.
pub async fn delete_mine(
    State(state): State<AppState>,
    MaybeAuth(browser): MaybeAuth,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = either(&state, browser, &headers).await?;
    let removed = store::delete_mine(&state.db, user.id).await?;
    state.bench.invalidate().await;
    let detail = json!({ "removed": removed });
    audit(&state, Some(user.id), None, "bench.deleted", detail).await;
    Ok(Json(json!({ "removed": removed })))
}

/// A moderator removes an account's sessions and refuses its future ones.
pub async fn exclude(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Path(user_id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    admin.require_role(role::ADMIN)?;
    let removed = store::exclude(&state.db, user_id)
        .await?
        .ok_or(ApiError::NotFound)?;
    state.bench.invalidate().await;
    let detail = json!({ "user": user_id, "removed": removed });
    audit(&state, Some(admin.id), None, "bench.excluded", detail).await;
    Ok(Json(json!({ "removed": removed })))
}

pub async fn include(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Path(user_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    admin.require_role(role::ADMIN)?;
    store::include(&state.db, user_id).await?;
    let detail = json!({ "user": user_id });
    audit(&state, Some(admin.id), None, "bench.included", detail).await;
    Ok(StatusCode::NO_CONTENT)
}
