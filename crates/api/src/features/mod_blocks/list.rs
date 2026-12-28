// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The list as launchers, game servers and the mod read it: a compact JWS (RFC 7515) signed with the
//! release key (`platform::release_key`), whose public half they carry in their own code, under a
//! `typ` of its own. Its serial goes up with every change and it says when it was signed, so an old copy
//! cannot stand in for the current one for long: a program needs a list of the last day.

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use time::OffsetDateTime;
use tokio::sync::Mutex;

use super::model::{Blocked, SignIn};
use super::store;
use crate::platform::crypto::sha256;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// The list's `typ`, so it is never taken for a release's manifest, nor one for it.
const LIST_TYPE: &str = "romevi-mod-blocklist+jws";
/// The form of the payload; a change old readers cannot read raises it.
const LIST_FORMAT: u32 = 1;
/// This instance makes the list again after this long: an entry made on another one shows then.
const FRESH_FOR: Duration = Duration::from_secs(30);
const CACHED: HeaderValue = HeaderValue::from_static("public, max-age=60");
/// Bytes of the list's SHA-256 in its ETag.
const ETAG_BYTES: usize = 12;

/// The list as served.
#[derive(Default)]
pub struct Cache(Mutex<Option<(Instant, Arc<Served>)>>);

struct Served {
    body: Bytes,
    etag: HeaderValue,
}

/// What the list says, signed at `issued` (seconds since 1970).
fn payload(
    blocked: Vec<Blocked>,
    serial: i64,
    issued: i64,
    vicemods_on: bool,
    sign_in: Option<SignIn>,
) -> Value {
    let (mut mods, mut pages, mut creators, mut sources) = (vec![], vec![], vec![], vec![]);
    for entry in blocked {
        let Blocked {
            kind,
            value,
            name,
            why,
        } = entry;
        match kind.as_str() {
            "file" => mods.push(json!({ "sha256": value, "name": name, "why": why })),
            "page" => pages.push(json!({ "page": value, "why": why })),
            "creator" => {
                if let Some((source, creator)) = value.split_once(':') {
                    creators.push(json!({ "source": source, "creator": creator, "why": why }));
                }
            }
            _ => sources.push(json!({ "source": value, "why": why })),
        }
    }
    // Off unless it is named here. Without a sign-in of ROME VI's own, players use their own token.
    let on: &[&str] = if vicemods_on { &["vicemods"] } else { &[] };
    let sign_in = sign_in.filter(|_| vicemods_on);
    json!({
        "format": LIST_FORMAT,
        "serial": serial,
        "issued": issued,
        "mods": mods,
        "pages": pages,
        "creators": creators,
        "sources_off": sources,
        "sources_on": on,
        "vicemods": sign_in,
    })
}

async fn make(state: &AppState) -> ApiResult<Served> {
    let key = state
        .config
        .release_key
        .as_ref()
        .ok_or(ApiError::Unavailable("the signed list"))?;
    let issued = OffsetDateTime::now_utc().unix_timestamp();
    let list = store::list(&state.db).await?;
    let blocked = store::blocked(&state.db).await?;
    let serial = list.serial;
    let on = list.vicemods_on;
    let text = key.sign(
        LIST_TYPE,
        &payload(blocked, serial, issued, on, list.sign_in()),
    );
    let etag = format!(
        "\"{}\"",
        hex::encode(&sha256(text.as_bytes())[..ETAG_BYTES])
    );
    let etag = HeaderValue::from_str(&etag).map_err(|error| ApiError::Internal(error.into()))?;
    Ok(Served {
        body: Bytes::from(text),
        etag,
    })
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

/// `GET /mods/blocked`; 503 while the portal has no release key.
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
    let text = HeaderValue::from_static("text/plain; charset=utf-8");
    let headers = [(header::CONTENT_TYPE, text), etag, cached];
    Ok((headers, served.body.clone()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_says_what_each_entry_blocks() {
        let entry = |kind: &str, value: &str| Blocked {
            kind: kind.into(),
            value: value.into(),
            name: "Benches".into(),
            why: "It harms PCs.".into(),
        };
        let blocked = vec![
            entry("file", "ab"),
            entry("page", "https://github.com/a/b"),
            entry("creator", "github:a"),
            entry("source", "vicemods"),
        ];
        let why = "It harms PCs.";
        assert_eq!(
            payload(blocked, 7, 1000, false, None),
            json!({ "format": 1, "serial": 7, "issued": 1000,
                "mods": [{ "sha256": "ab", "name": "Benches", "why": why }],
                "pages": [{ "page": "https://github.com/a/b", "why": why }],
                "creators": [{ "source": "github", "creator": "a", "why": why }],
                "sources_off": [{ "source": "vicemods", "why": why }],
                "sources_on": [], "vicemods": null })
        );
        let on = payload(vec![], 8, 1000, true, None);
        assert_eq!(on["sources_on"], json!(["vicemods"]));
        assert_eq!(on["vicemods"], Value::Null, "with the players' own tokens");
    }
}
