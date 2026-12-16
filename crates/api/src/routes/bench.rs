// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The community benchmark's API. The launcher sends one measured session at a time for its
//! signed-in account; everyone reads the aggregate. The rules are in `docs/bench.md`.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Serialize;
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::bench::{self, aggregate};
use crate::identity::{Auth, MaybeAuth, User, audit, role};
use crate::identity::{LauncherAuth, launcher_token};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::limits::check;
use crate::state::AppState;

/// An account must be at least this old to share sessions: one vote per account only means
/// something when accounts are not free to mint on the spot.
pub const MIN_ACCOUNT_DAYS: i64 = 7;
/// The aggregate is rebuilt at most this often (and at once on this instance after a change).
const FRESH_FOR: Duration = Duration::from_secs(300);
/// The channels everyone sees; Dev is in the aggregate only for developer accounts.
const PUBLIC: [&str; 3] = ["release", "beta", "alpha"];
const ALL: [&str; 4] = ["release", "beta", "alpha", "dev"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", axum::routing::post(submit))
        .route("/aggregate", get(published))
        .route("/schema", get(schema))
        .route("/mine", get(mine).delete(delete_mine))
        .route("/exclusions/{user_id}", put(exclude).delete(include))
}

/// The aggregate as served: its JSON and ETag, for everyone and for developers.
#[derive(Default)]
pub struct Cache {
    public: Mutex<Option<(Instant, Arc<Served>)>>,
    developer: Mutex<Option<(Instant, Arc<Served>)>>,
}

pub struct Served {
    body: Bytes,
    etag: String,
}

impl Cache {
    async fn get(&self, state: &AppState, developer: bool) -> ApiResult<Arc<Served>> {
        let mut slot = if developer {
            self.developer.lock().await
        } else {
            self.public.lock().await
        };
        if let Some((at, served)) = slot.as_ref()
            && at.elapsed() < FRESH_FOR
        {
            return Ok(served.clone());
        }
        let records = records(state, None).await?;
        let (agg, _) = aggregate::build(&records, if developer { &ALL } else { &PUBLIC }, today());
        let body = Bytes::from(serde_json::to_vec(&agg).map_err(|e| ApiError::Internal(e.into()))?);
        let etag = format!(
            "\"{}\"",
            hex::encode(&crate::platform::crypto::sha256(&body)[..12])
        );
        let served = Arc::new(Served { body, etag });
        *slot = Some((Instant::now(), served.clone()));
        Ok(served)
    }

    pub async fn invalidate(&self) {
        *self.public.lock().await = None;
        *self.developer.lock().await = None;
    }
}

fn today() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

/// The stored contributions, all of them or one build's.
async fn records(
    state: &AppState,
    build: Option<(&str, &str)>,
) -> ApiResult<Vec<aggregate::Record>> {
    let rows: Vec<(Uuid, Uuid, Value)> = match build {
        Some((channel, b)) => {
            sqlx::query_as("SELECT id, user_id, payload FROM bench_contributions WHERE channel = $1 AND build = $2")
                .bind(channel)
                .bind(b)
                .fetch_all(&state.db)
                .await?
        }
        None => sqlx::query_as("SELECT id, user_id, payload FROM bench_contributions").fetch_all(&state.db).await?,
    };
    Ok(rows
        .into_iter()
        .map(|(id, account, payload)| aggregate::Record {
            id,
            account,
            payload,
        })
        .collect())
}

#[derive(Serialize)]
struct Accepted {
    id: Uuid,
    /// The row this session counts in, with that row's level.
    row: Option<aggregate::Placement>,
    /// A session already shared under the same build and setup was replaced.
    replaced: bool,
}

/// Checks the account, then the payload, and keeps it. Refusals carry the code the launcher
/// shows a reason for: a payload rule's code (400), `excluded`, `untrusted`, `account-age` or
/// `channel` (403), `duplicate` (409).
async fn submit(
    State(state): State<AppState>,
    LauncherAuth(user): LauncherAuth,
    body: Bytes,
) -> ApiResult<(StatusCode, Json<Accepted>)> {
    check(&state.limits.bench, &user.id)?;
    let excluded: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM bench_exclusions WHERE user_id = $1)")
            .bind(user.id)
            .fetch_one(&state.db)
            .await?;
    if excluded {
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
    let text = std::str::from_utf8(&body)
        .map_err(|_| ApiError::bad("not-json", "payload is not valid JSON"))?;
    let payload = bench::validate_text(text).map_err(|r| ApiError::bad(r.code, r.detail))?;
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
    if let Some(fps) = &fps {
        let copied: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM bench_contributions WHERE channel = $1 AND build = $2 AND fps = $3 AND user_id <> $4)",
        )
        .bind(&channel)
        .bind(&build)
        .bind(fps)
        .bind(user.id)
        .fetch_one(&state.db)
        .await?;
        if copied {
            return Err(ApiError::conflict(
                "duplicate",
                "another account already shared exactly these readings",
            ));
        }
    }
    let key = bench::contribution_key(&payload);
    let id = Uuid::now_v7();
    // A newer session under the same key replaces the older one, and takes a new id so it
    // counts as the account's most recent.
    let (stored, inserted): (Uuid, bool) = sqlx::query_as(
        "INSERT INTO bench_contributions (id, user_id, contribution_key, channel, build, fps, payload) \
         VALUES ($1, $2, $3, $4, $5, $6, $7) \
         ON CONFLICT (user_id, contribution_key) DO UPDATE SET id = EXCLUDED.id, fps = EXCLUDED.fps, \
         payload = EXCLUDED.payload, created_at = now() \
         RETURNING id, (xmax = 0)",
    )
    .bind(id)
    .bind(user.id)
    .bind(&key)
    .bind(&channel)
    .bind(&build)
    .bind(&fps)
    .bind(&payload)
    .fetch_one(&state.db)
    .await?;
    state.bench.invalidate().await;
    let build_records = records(&state, Some((&channel, &build))).await?;
    let (_, placement) = aggregate::build(&build_records, &ALL, today());
    Ok((
        StatusCode::CREATED,
        Json(Accepted {
            id: stored,
            row: placement.get(&stored).cloned(),
            replaced: !inserted,
        }),
    ))
}

/// The aggregate. Public and cacheable; a developer's launcher (by its token) also sees Dev.
async fn published(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let developer = launcher_token::load(&headers, &state)
        .await?
        .is_some_and(|u| u.has_role(role::DEVELOPER));
    let served = state.bench.get(&state, developer).await?;
    let cache = if developer {
        "private, max-age=300"
    } else {
        "public, max-age=300"
    };
    let etag = HeaderValue::from_str(&served.etag).map_err(|e| ApiError::Internal(e.into()))?;
    if headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|v| v.as_bytes() == served.etag.as_bytes())
    {
        return Ok((
            StatusCode::NOT_MODIFIED,
            [
                (header::ETAG, etag),
                (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
            ],
        )
            .into_response());
    }
    Ok((
        [
            (
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/json"),
            ),
            (header::ETAG, etag),
            (header::CACHE_CONTROL, HeaderValue::from_static(cache)),
        ],
        served.body.clone(),
    )
        .into_response())
}

async fn schema() -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/schema+json"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        bench::SCHEMA,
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

#[derive(Serialize, sqlx::FromRow)]
struct Mine {
    id: Uuid,
    channel: String,
    build: String,
    version: Option<String>,
    gpu: Option<String>,
    seconds: Option<i64>,
    #[serde(with = "time::serde::rfc3339")]
    created_at: OffsetDateTime,
}

/// What this account has shared, newest first.
async fn mine(
    State(state): State<AppState>,
    MaybeAuth(browser): MaybeAuth,
    headers: HeaderMap,
) -> ApiResult<Json<Vec<Mine>>> {
    let user = either(&state, browser, &headers).await?;
    Ok(Json(
        sqlx::query_as::<_, Mine>(
            "SELECT id, channel, build, payload->>'bv' AS version, payload->>'gpu' AS gpu, \
             (payload->>'len')::bigint AS seconds, created_at FROM bench_contributions \
             WHERE user_id = $1 ORDER BY created_at DESC LIMIT 1000",
        )
        .bind(user.id)
        .fetch_all(&state.db)
        .await?,
    ))
}

/// Removes everything this account shared; the aggregate drops it at its next rebuild.
async fn delete_mine(
    State(state): State<AppState>,
    MaybeAuth(browser): MaybeAuth,
    headers: HeaderMap,
) -> ApiResult<Json<Value>> {
    let user = either(&state, browser, &headers).await?;
    let removed = sqlx::query("DELETE FROM bench_contributions WHERE user_id = $1")
        .bind(user.id)
        .execute(&state.db)
        .await?
        .rows_affected();
    state.bench.invalidate().await;
    audit(
        &state,
        Some(user.id),
        None,
        "bench.deleted",
        json!({ "removed": removed }),
    )
    .await;
    Ok(Json(json!({ "removed": removed })))
}

/// A moderator removes an account's sessions and refuses its future ones.
async fn exclude(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Path(user_id): Path<Uuid>,
) -> ApiResult<Json<Value>> {
    admin.require_role(role::ADMIN)?;
    let mut tx = state.db.begin().await?;
    let known: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM users WHERE id = $1)")
        .bind(user_id)
        .fetch_one(&mut *tx)
        .await?;
    if !known {
        return Err(ApiError::NotFound);
    }
    sqlx::query("INSERT INTO bench_exclusions (user_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    let removed = sqlx::query("DELETE FROM bench_contributions WHERE user_id = $1")
        .bind(user_id)
        .execute(&mut *tx)
        .await?
        .rows_affected();
    tx.commit().await?;
    state.bench.invalidate().await;
    audit(
        &state,
        Some(admin.id),
        None,
        "bench.excluded",
        json!({ "user": user_id, "removed": removed }),
    )
    .await;
    Ok(Json(json!({ "removed": removed })))
}

async fn include(
    State(state): State<AppState>,
    Auth(admin): Auth,
    Path(user_id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    admin.require_role(role::ADMIN)?;
    sqlx::query("DELETE FROM bench_exclusions WHERE user_id = $1")
        .bind(user_id)
        .execute(&state.db)
        .await?;
    audit(
        &state,
        Some(admin.id),
        None,
        "bench.included",
        json!({ "user": user_id }),
    )
    .await;
    Ok(StatusCode::NO_CONTENT)
}
