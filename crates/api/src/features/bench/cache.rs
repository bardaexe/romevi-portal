// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The aggregate as served, rebuilt at most every few minutes (and at once on this instance
//! after a change).

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Bytes;
use time::OffsetDateTime;
use tokio::sync::Mutex;

use super::{ALL, PUBLIC, aggregate, store};
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// Bytes of the body's SHA-256 in its ETag.
const ETAG_BYTES: usize = 12;

/// The aggregate is rebuilt at most this often.
const FRESH_FOR: Duration = Duration::from_secs(300);

/// The aggregate as served: its JSON and ETag, for everyone and for developers.
#[derive(Default)]
pub struct Cache {
    public: Mutex<Option<(Instant, Arc<Served>)>>,
    developer: Mutex<Option<(Instant, Arc<Served>)>>,
}

pub struct Served {
    pub body: Bytes,
    pub etag: String,
}

pub fn today() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

/// The stored contributions, all of them or one build's.
pub async fn records(
    state: &AppState,
    build: Option<(&str, &str)>,
) -> ApiResult<Vec<aggregate::Record>> {
    let rows = store::records(&state.db, build).await?;
    Ok(rows
        .into_iter()
        .map(|(id, account, payload)| aggregate::Record {
            id,
            account,
            payload,
        })
        .collect())
}

impl Cache {
    pub async fn get(&self, state: &AppState, developer: bool) -> ApiResult<Arc<Served>> {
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
        let channels: &[&str] = if developer { &ALL } else { &PUBLIC };
        let (agg, _) = aggregate::build(&records, channels, today());
        let body = Bytes::from(
            serde_json::to_vec(&agg).map_err(|error| ApiError::Internal(error.into()))?,
        );
        let etag = format!(
            "\"{}\"",
            hex::encode(&crate::platform::crypto::sha256(&body)[..ETAG_BYTES])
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
