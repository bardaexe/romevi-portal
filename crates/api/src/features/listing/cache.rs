// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The list's copy on this instance, so a crowd of launchers costs one query per instance per
//! rebuild. While the database's notifications arrive, the copy lives until something changes
//! (`romevi_listing`, [`ListCache::outdated`]) or a row could change with time alone (a lease or
//! a probe running out), at most [`LIST_MAX_AGE`]; while they do not, [`FRESH_FOR`].

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use super::Kind;
use super::model::Listing;
use super::store;
use crate::platform::error::ApiResult;
use crate::state::AppState;

/// The copy's age up to which it is served although something changed, and its whole life
/// while notifications do not arrive.
const FRESH_FOR: Duration = Duration::from_secs(5);
/// The copy's longest life when nothing is known to have changed.
const LIST_MAX_AGE: Duration = Duration::from_secs(60);

struct Snapshot {
    built: Instant,
    /// How long until a row of the copy can change with time alone.
    settled_for: Duration,
    list: Arc<Vec<Listing>>,
}

#[derive(Default)]
pub struct ListCache {
    snapshot: Mutex<Option<Snapshot>>,
    /// Something the list shows changed since the copy was built (a notification said so).
    outdated: AtomicBool,
}

/// Whether a copy this old may still be served.
fn usable(age: Duration, settled_for: Duration, outdated: bool, live: bool) -> bool {
    if !live || outdated {
        age < FRESH_FOR
    } else {
        age < settled_for
    }
}

/// How long the rows can stay as they are: the least of their settled seconds, within
/// `0..=LIST_MAX_AGE` (no rows: [`LIST_MAX_AGE`]).
fn settled_for(list: &[Listing]) -> Duration {
    let least = list
        .iter()
        .map(|server| server.settled_seconds)
        .fold(LIST_MAX_AGE.as_secs_f64(), f64::min);
    Duration::try_from_secs_f64(least.max(0.0))
        .unwrap_or(Duration::ZERO)
        .min(LIST_MAX_AGE)
}

impl ListCache {
    pub async fn get(&self, state: &AppState) -> ApiResult<Arc<Vec<Listing>>> {
        // Holding the lock through the query: concurrent requests wait for one rebuild
        // instead of each running their own.
        let mut slot = self.snapshot.lock().await;
        if let Some(snapshot) = slot.as_ref()
            && usable(
                snapshot.built.elapsed(),
                snapshot.settled_for,
                self.outdated.load(Ordering::Acquire),
                state.notices.live(),
            )
        {
            return Ok(snapshot.list.clone());
        }
        // Cleared before the query: a change announced during it marks the new copy again.
        self.outdated.store(false, Ordering::Release);
        let built = Instant::now();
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
        *slot = Some(Snapshot {
            built,
            settled_for: settled_for(&list),
            list: list.clone(),
        });
        Ok(list)
    }

    /// Something the list shows changed (on any instance): the copy is served at most
    /// [`FRESH_FOR`] after it was built.
    pub fn outdated(&self) {
        self.outdated.store(true, Ordering::Release);
    }

    /// Drops the copy so the next request sees an owner's change at once (on this instance).
    pub async fn invalidate(&self) {
        *self.snapshot.lock().await = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_is_served_until_something_changes() {
        let settled = Duration::from_secs(40);
        // (age in seconds, outdated, live, served)
        for (age, outdated, live, served) in [
            (4, false, false, true),
            (5, false, false, false),
            (39, false, true, true),
            (40, false, true, false),
            (4, true, true, true),
            (5, true, true, false),
        ] {
            assert_eq!(
                usable(Duration::from_secs(age), settled, outdated, live),
                served,
                "age {age}, outdated {outdated}, live {live}"
            );
        }
    }
}
