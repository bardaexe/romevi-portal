// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The license keys this instance looked up lately, by the key's SHA-256 (never the key), so a
//! game server's every request does not ask the database who it is.
//!
//! A rotated or deleted key must stop at once. The instance that rotates or deletes drops the
//! entry itself ([`LicenseCache::forget_server`]); every other instance hears it from PostgreSQL
//! (`romevi_licenses`, triggers on `servers`, `users` and `plans`: [`subscription`]). While the
//! notification connection is down, an entry lives at most [`FALLBACK_LIFETIME`]; each time the
//! connection is made, the whole cache goes, since announcements may have been missed. A lookup
//! that found no server is never kept, so a new key works at once.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use futures::FutureExt;
use uuid::Uuid;

use crate::platform::notices::{Notice, Subscription};
use crate::state::AppState;

/// How long an entry is trusted when it cannot be known to be current: kept while the
/// notification connection was down, or past a reconnect.
pub const FALLBACK_LIFETIME: Duration = Duration::from_secs(60);
/// The most keys remembered; past it the cache starts over (one lookup each).
const KEYS_MAX: usize = 10_000;
/// The channel key rotations, deletions and owners' changes are announced on (migration 0023).
const CHANNEL: &str = "romevi_licenses";
/// Announcement payloads: a server whose key changed or went, an owner whose account or plan
/// changed (each followed by the id), or everything (a plan's limits changed).
const SERVER_PAYLOAD: &str = "server:";
const OWNER_PAYLOAD: &str = "owner:";
const ALL_PAYLOAD: &str = "all";

/// What a key's lookup found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Found {
    pub server_id: Uuid,
    pub owner_id: Uuid,
    pub max_slots: Option<i32>,
    /// The owner's account is disabled.
    pub disabled: bool,
}

struct Entry {
    found: Found,
    at: Instant,
    /// The notification connection's number when the entry was kept, if notifications arrived.
    connection: Option<u64>,
}

/// Whether an entry of this age, kept in `kept_in`, may be used now: inside the fallback
/// lifetime, or for as long as the connection it was kept in is still the live one.
fn trusted(age: Duration, kept_in: Option<u64>, live_connection: Option<u64>) -> bool {
    age < FALLBACK_LIFETIME || (kept_in.is_some() && kept_in == live_connection)
}

#[derive(Default)]
pub struct LicenseCache {
    entries: Mutex<HashMap<[u8; 32], Entry>>,
    /// Counts every drop: a lookup that raced one is not kept.
    drops: AtomicU64,
}

impl LicenseCache {
    fn entries(&self) -> MutexGuard<'_, HashMap<[u8; 32], Entry>> {
        self.entries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The drop count, read before a lookup and handed to [`LicenseCache::keep`].
    pub fn drops(&self) -> u64 {
        self.drops.load(Ordering::Acquire)
    }

    /// The cached lookup of the key with this hash, if it may be trusted (`live_connection`: the
    /// notification connection's number while notifications arrive, else None).
    pub fn get(&self, hash: &[u8; 32], live_connection: Option<u64>) -> Option<Found> {
        self.get_at(hash, live_connection, Instant::now())
    }

    fn get_at(&self, hash: &[u8; 32], live_connection: Option<u64>, now: Instant) -> Option<Found> {
        let mut entries = self.entries();
        let entry = entries.get(hash)?;
        if trusted(
            now.saturating_duration_since(entry.at),
            entry.connection,
            live_connection,
        ) {
            return Some(entry.found);
        }
        entries.remove(hash);
        None
    }

    /// Keeps a lookup's result, unless something was dropped since `drops_before` was read (the
    /// lookup may have read what that drop announced as gone).
    pub fn keep(
        &self,
        hash: [u8; 32],
        found: Found,
        live_connection: Option<u64>,
        drops_before: u64,
    ) {
        self.keep_at(hash, found, live_connection, drops_before, Instant::now());
    }

    fn keep_at(
        &self,
        hash: [u8; 32],
        found: Found,
        live_connection: Option<u64>,
        drops_before: u64,
        now: Instant,
    ) {
        let mut entries = self.entries();
        // Read under the lock every drop takes, so no drop slips in between.
        if self.drops() != drops_before {
            return;
        }
        if entries.len() >= KEYS_MAX && !entries.contains_key(&hash) {
            entries.clear();
        }
        entries.insert(
            hash,
            Entry {
                found,
                at: now,
                connection: live_connection,
            },
        );
    }

    /// Drops the entries `gone` picks.
    fn drop_where(&self, gone: impl Fn(&Found) -> bool) {
        let mut entries = self.entries();
        self.drops.fetch_add(1, Ordering::AcqRel);
        entries.retain(|_, entry| !gone(&entry.found));
    }

    /// The server's key was rotated, or the server deleted: its entry goes.
    pub fn forget_server(&self, server: Uuid) {
        self.drop_where(|found| found.server_id == server);
    }

    /// The owner's account or plan changed: the entries of their servers go.
    pub fn forget_owner(&self, owner: Uuid) {
        self.drop_where(|found| found.owner_id == owner);
    }

    /// Everything goes (a plan changed, or announcements may have been missed).
    pub fn clear(&self) {
        self.drop_where(|_| true);
    }

    /// What an announcement says goes.
    fn announced(&self, payload: &str) {
        if let Some(server) = payload.strip_prefix(SERVER_PAYLOAD) {
            match server.parse() {
                Ok(server) => self.forget_server(server),
                Err(_) => self.clear(),
            }
        } else if let Some(owner) = payload.strip_prefix(OWNER_PAYLOAD) {
            match owner.parse() {
                Ok(owner) => self.forget_owner(owner),
                Err(_) => self.clear(),
            }
        } else {
            if payload != ALL_PAYLOAD {
                tracing::warn!(%payload, "a license announcement not understood; dropping all");
            }
            // Dropping everything is always safe.
            self.clear();
        }
    }
}

/// Announced rotations, deletions and owners' changes drop their entries on this instance; when
/// the connection is made (again), everything goes.
pub fn subscription(state: AppState) -> Subscription {
    Subscription {
        channel: CHANNEL,
        handler: Arc::new(move |notice| {
            match notice {
                Notice::Received(payload) => state.licenses.announced(&payload),
                Notice::Connected => state.licenses.clear(),
            }
            futures::future::ready(Ok(())).boxed()
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(server: Uuid, owner: Uuid) -> Found {
        Found {
            server_id: server,
            owner_id: owner,
            max_slots: None,
            disabled: false,
        }
    }

    #[test]
    fn entries_live_for_their_connection_or_the_fallback_lifetime() {
        let cache = LicenseCache::default();
        let started = Instant::now();
        let (server, owner) = (Uuid::now_v7(), Uuid::now_v7());
        let hash = [1u8; 32];
        let later = |seconds| started + Duration::from_secs(seconds);
        // Kept while connection 3 was live: trusted while it is, however old.
        cache.keep_at(hash, found(server, owner), Some(3), cache.drops(), started);
        assert!(cache.get_at(&hash, Some(3), later(3600)).is_some());
        // The connection lost: trusted only inside the fallback lifetime.
        assert!(cache.get_at(&hash, None, later(59)).is_some());
        assert!(cache.get_at(&hash, None, later(60)).is_none());
        // Kept while notifications did not arrive: the fallback lifetime, even once they do.
        cache.keep_at(hash, found(server, owner), None, cache.drops(), started);
        assert!(cache.get_at(&hash, None, later(59)).is_some());
        assert!(cache.get_at(&hash, Some(4), later(60)).is_none());
        // Kept in an earlier connection: the fallback lifetime.
        cache.keep_at(hash, found(server, owner), Some(3), cache.drops(), started);
        assert!(cache.get_at(&hash, Some(4), later(60)).is_none());
    }

    #[test]
    fn drops_go_by_server_owner_or_all_and_win_races() {
        let cache = LicenseCache::default();
        let now = Instant::now();
        let (one, two, owner) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
        let keep = |hash: [u8; 32], server| {
            cache.keep_at(hash, found(server, owner), Some(1), cache.drops(), now)
        };
        keep([1; 32], one);
        keep([2; 32], two);
        cache.announced(&format!("{SERVER_PAYLOAD}{one}"));
        assert!(cache.get_at(&[1; 32], Some(1), now).is_none());
        assert!(cache.get_at(&[2; 32], Some(1), now).is_some());
        cache.announced(&format!("{OWNER_PAYLOAD}{owner}"));
        assert!(cache.get_at(&[2; 32], Some(1), now).is_none());
        keep([2; 32], two);
        cache.announced(ALL_PAYLOAD);
        assert!(cache.get_at(&[2; 32], Some(1), now).is_none());
        // A lookup that raced a drop is not kept.
        let before = cache.drops();
        cache.forget_server(two);
        cache.keep_at([2; 32], found(two, owner), Some(1), before, now);
        assert!(cache.get_at(&[2; 32], Some(1), now).is_none());
    }
}
