// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The list's copy on this instance: rebuilt from the database at most every few seconds, so a
//! crowd of launchers costs one query per instance per interval.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use super::Kind;
use super::model::Listing;
use super::store;
use crate::platform::error::ApiResult;
use crate::state::AppState;

const FRESH_FOR: Duration = Duration::from_secs(5);

#[derive(Default)]
pub struct ListCache {
    snapshot: Mutex<Option<(Instant, Arc<Vec<Listing>>)>>,
}

impl ListCache {
    pub async fn get(&self, state: &AppState) -> ApiResult<Arc<Vec<Listing>>> {
        // Holding the lock through the query: concurrent requests wait for one rebuild
        // instead of each running their own.
        let mut slot = self.snapshot.lock().await;
        if let Some((at, list)) = slot.as_ref()
            && at.elapsed() < FRESH_FOR
        {
            return Ok(list.clone());
        }
        let list: Arc<Vec<Listing>> = Arc::new(
            store::listed(&state.db)
                .await?
                .into_iter()
                .map(|server| Listing {
                    icon_url: server
                        .icon
                        .as_deref()
                        .map(|tag| Kind::Icon.url(server.id, tag)),
                    ..server
                })
                .collect(),
        );
        *slot = Some((Instant::now(), list.clone()));
        Ok(list)
    }

    /// Drops the copy so the next request sees an owner's change at once (on this instance).
    pub async fn invalidate(&self) {
        *self.snapshot.lock().await = None;
    }
}
