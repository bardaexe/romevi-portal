// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The list as launchers, game servers and the mod read it: a compact JWS (RFC 7515) signed with the
//! release key (`platform::release_key`), whose public half they carry in their own code, under a
//! `typ` of its own. It says when it was made and until when it holds, so an old copy cannot stand
//! in for the current one for long.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::sync::Mutex;

use super::model::Blocked;
use super::store;
use crate::platform::crypto::sha256;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The list's `typ`, so it is never taken for a release's manifest, nor one for it.
const LIST_TYPE: &str = "romevi-mod-blocks+jws";
/// The form of the payload; a change old launchers cannot read raises it.
const LIST_FORMAT: u32 = 1;
/// How long a list holds, in seconds: without a newer one no program is loaded after that.
const HOLDS_SECONDS: i64 = 24 * 60 * 60;
/// This instance makes the list again after this long: an entry made on another one shows then.
const FRESH_FOR: Duration = Duration::from_secs(30);
const CACHED: HeaderValue = HeaderValue::from_static("public, max-age=60");
/// Bytes of the body's SHA-256 in its ETag.
const ETAG_BYTES: usize = 12;

/// The list as served.
#[derive(Default)]
pub struct Cache(Mutex<Option<(Instant, Arc<Served>)>>);

struct Served {
    body: Bytes,
    etag: HeaderValue,
}

/// What the list says at `now` (seconds since 1970).
fn payload(blocked: Vec<Blocked>, now: i64) -> Value {
    let mut files = BTreeMap::new();
    let mut mods = BTreeMap::new();
    for entry in blocked {
        if let Some(hash) = entry.sha256 {
            files.insert(hash, entry.why);
        } else if let Some(key) = entry.mod_key {
            mods.insert(key, entry.why);
        }
    }
    json!({
        "format": LIST_FORMAT,
        "issued_at": now,
        "expires_at": now + HOLDS_SECONDS,
        "files": files,
        "mods": mods,
    })
}

async fn make(state: &AppState) -> ApiResult<Served> {
    let key = state
        .config
        .release_key
        .as_ref()
        .ok_or(ApiError::Unavailable("the signed list"))?;
    let now = OffsetDateTime::now_utc().unix_timestamp();
    let list = key.sign(LIST_TYPE, &payload(store::blocked(&state.db).await?, now));
    let body = Bytes::from(json!({ "list": list }).to_string());
    let etag = format!("\"{}\"", hex::encode(&sha256(&body)[..ETAG_BYTES]));
    let etag = HeaderValue::from_str(&etag).map_err(|error| ApiError::Internal(error.into()))?;
    Ok(Served { body, etag })
}

impl Cache {
    async fn get(&self, state: &AppState) -> ApiResult<Arc<Served>> {
        let mut slot = self.0.lock().await;
        if let Some((at, served)) = slot.as_ref()
            && at.elapsed() < FRESH_FOR
        {
            return Ok(served.clone());
        }
        let served = Arc::new(make(state).await?);
        *slot = Some((Instant::now(), served.clone()));
        Ok(served)
    }

    /// The list changed: the next one asked for is made anew.
    pub async fn invalidate(&self) {
        *self.0.lock().await = None;
    }
}

/// `GET /public/mod-blocks`; 503 while the portal has no release key.
pub async fn published(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Response> {
    let served = state.mod_blocks.get(&state).await?;
    let same = headers
        .get(header::IF_NONE_MATCH)
        .is_some_and(|known| *known == served.etag);
    let etag = (header::ETAG, served.etag.clone());
    let cached = (header::CACHE_CONTROL, CACHED);
    if same {
        return Ok((StatusCode::NOT_MODIFIED, [etag, cached]).into_response());
    }
    let json = HeaderValue::from_static("application/json");
    let headers = [(header::CONTENT_TYPE, json), etag, cached];
    Ok((headers, served.body.clone()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_names_files_and_mods_and_holds_a_day() {
        let entry = |sha256: Option<&str>, mod_key: Option<&str>, why: &str| Blocked {
            sha256: sha256.map(Into::into),
            mod_key: mod_key.map(Into::into),
            why: why.into(),
        };
        let blocked = vec![
            entry(Some("ab"), None, "harmful"),
            entry(None, Some("github:a/b"), "rights"),
        ];
        assert_eq!(
            payload(blocked, 1000),
            json!({ "format": 1, "issued_at": 1000, "expires_at": 1000 + 86_400,
                "files": { "ab": "harmful" }, "mods": { "github:a/b": "rights" } })
        );
    }
}
