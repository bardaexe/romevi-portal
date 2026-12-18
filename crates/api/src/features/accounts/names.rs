// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Is a username or email taken? Each API instance answers from bloom filters in memory, so the
//! sign-up form can check as people type without a database query per keystroke.
//!
//! A bloom filter never says "free" for a taken name, but can say "maybe taken" for a free one:
//! only those maybe-taken answers are confirmed in the database. The database's unique indexes
//! stay the authority when an account is actually created.
//!
//! New and changed names reach every instance through Postgres `NOTIFY romevi_names` (a trigger on
//! `users`), on the instance's one notification connection ([`subscription`]). If that
//! connection drops, notifications may be lost, so the filters are rebuilt from the table each
//! time it is made, and every few hours anyway ([`rebuild_regularly`]: filters cannot forget a
//! name, and a rebuild also grows them).

use std::hash::BuildHasher;
use std::sync::{Arc, RwLock};
use std::time::Duration;

use futures::FutureExt;
use sqlx::PgPool;

use super::store;
use crate::platform::notices::{Notice, Subscription};

/// The fewest items a filter is sized for.
const MIN_CAPACITY: usize = 1024;
/// Bits per item for about a 0.1 % false-positive rate (-ln 0.001 / (ln 2)^2 = 14.4, rounded up).
const BITS_PER_ITEM: usize = 15;
/// Hashes per item, for that rate (14.4 × ln 2 = 10).
const HASHES: u32 = 10;
/// Bits in one word of the filter.
const WORD_BITS: usize = u64::BITS as usize;
/// Mixed into the second hash so it differs from the first: the 32-bit golden ratio.
const STEP_SEED: u32 = 0x9e37_79b9;
/// The fewest items the filters are sized for when rebuilt from the table.
const MIN_RELOAD_CAPACITY: usize = 100_000;
/// The channel the `users` trigger announces new and changed names on (migration 0003).
const CHANNEL: &str = "romevi_names";
/// How often the filters are rebuilt from the table anyway.
const REBUILD_EVERY: Duration = Duration::from_secs(6 * 3600);

pub struct Bloom {
    bits: Vec<u64>,
    hashes: u32,
    capacity: usize,
    count: usize,
    keys: std::collections::hash_map::RandomState,
}

impl Bloom {
    /// A filter for `capacity` items at about a 0.1 % false-positive rate.
    pub fn new(capacity: usize) -> Self {
        let capacity = capacity.max(MIN_CAPACITY);
        // m = -n ln p / (ln 2)^2 with p = 0.001: about 14.4 bits an item; k = 10.
        let bits = capacity.saturating_mul(BITS_PER_ITEM).div_ceil(WORD_BITS);
        Self {
            bits: vec![0; bits],
            hashes: HASHES,
            capacity,
            count: 0,
            keys: std::collections::hash_map::RandomState::new(),
        }
    }

    fn positions(&self, item: &str) -> impl Iterator<Item = usize> + use<> {
        let first_hash = self.keys.hash_one(item);

        let step = self.keys.hash_one((item, STEP_SEED)) | 1;
        let bit_count = (self.bits.len() * WORD_BITS) as u64;
        (0..u64::from(self.hashes))
            .map(move |i| (first_hash.wrapping_add(i.wrapping_mul(step)) % bit_count) as usize)
    }

    pub fn insert(&mut self, item: &str) {
        for position in self.positions(item).collect::<Vec<_>>() {
            self.bits[position / WORD_BITS] |= 1 << (position % WORD_BITS);
        }
        self.count += 1;
    }

    pub fn may_contain(&self, item: &str) -> bool {
        self.positions(item)
            .all(|position| self.bits[position / WORD_BITS] & (1 << (position % WORD_BITS)) != 0)
    }

    pub fn full(&self) -> bool {
        self.count > self.capacity
    }
}

struct Filters {
    usernames: Bloom,
    emails: Bloom,
}

pub struct NameFilter {
    filters: RwLock<Filters>,
}

pub fn normalise(name: &str) -> String {
    name.trim().to_lowercase()
}

impl NameFilter {
    pub fn empty() -> Self {
        Self {
            filters: RwLock::new(Filters {
                usernames: Bloom::new(0),
                emails: Bloom::new(0),
            }),
        }
    }

    pub fn add(&self, username: Option<&str>, email: Option<&str>) {
        let mut filters = self
            .filters
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(name) = username {
            filters.usernames.insert(&normalise(name));
        }
        if let Some(address) = email {
            filters.emails.insert(&normalise(address));
        }
    }

    pub fn may_have_username(&self, username: &str) -> bool {
        let filters = self
            .filters
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        filters.usernames.may_contain(&normalise(username))
    }

    pub fn may_have_email(&self, email: &str) -> bool {
        let filters = self
            .filters
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        filters.emails.may_contain(&normalise(email))
    }

    fn full(&self) -> bool {
        let filters = self
            .filters
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        filters.usernames.full() || filters.emails.full()
    }

    /// Rebuilds both filters from the table, sized for twice the current count.
    pub async fn reload(&self, db: &PgPool) -> anyhow::Result<()> {
        use futures::TryStreamExt;
        let count = store::user_count(db).await?;
        let capacity = (count as usize).saturating_mul(2).max(MIN_RELOAD_CAPACITY);
        let mut fresh = Filters {
            usernames: Bloom::new(capacity),
            emails: Bloom::new(capacity),
        };
        let mut rows = std::pin::pin!(store::all_names(db));
        while let Some((username, email)) = rows.try_next().await? {
            fresh.usernames.insert(&username);
            if let Some(email) = email {
                fresh.emails.insert(&email);
            }
        }
        // Names added while the rebuild read the table arrive by notification afterwards, or
        // were already read: both filters only ever gain names, so nothing is lost.
        *self
            .filters
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = fresh;
        tracing::info!(count, "name filters rebuilt");
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct Announcement {
    username: Option<String>,
    email: Option<String>,
}

/// Keeps `filter` in step with the table through the notifications: rebuilt each time the
/// connection is made (anything announced before may have been missed), and each announced name
/// added (rebuilt, and so grown, when a filter is full).
pub fn subscription(filter: Arc<NameFilter>, db: PgPool) -> Subscription {
    Subscription {
        channel: CHANNEL,
        handler: Arc::new(move |notice| {
            let (filter, db) = (filter.clone(), db.clone());
            async move {
                match notice {
                    Notice::Connected => filter.reload(&db).await,
                    Notice::Received(payload) => {
                        if let Ok(announcement) = serde_json::from_str::<Announcement>(&payload) {
                            filter.add(
                                announcement.username.as_deref(),
                                announcement.email.as_deref(),
                            );
                        }
                        if filter.full() {
                            filter.reload(&db).await?;
                        }
                        Ok(())
                    }
                }
            }
            .boxed()
        }),
    }
}

/// Rebuilds the filters from the table every few hours, for ever. A failed rebuild is a warning;
/// the filters stay as they are until the next.
pub async fn rebuild_regularly(filter: Arc<NameFilter>, db: PgPool) {
    let mut rebuild = tokio::time::interval(REBUILD_EVERY);
    rebuild.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // The first tick is at once; the filters were just built.
    rebuild.tick().await;
    loop {
        rebuild.tick().await;
        if let Err(error) = filter.reload(&db).await {
            tracing::warn!(%error, "could not rebuild the name filters");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserted_items_are_always_found_and_others_rarely() {
        let mut bloom = Bloom::new(10_000);
        for i in 0..10_000 {
            bloom.insert(&format!("user{i}"));
        }
        assert!((0..10_000).all(|i| bloom.may_contain(&format!("user{i}"))));
        let false_positives = (0..10_000)
            .filter(|i| bloom.may_contain(&format!("other{i}")))
            .count();
        assert!(false_positives < 50, "{false_positives} false positives");
    }

    #[test]
    fn names_compare_case_insensitively() {
        let filter = NameFilter::empty();
        filter.add(Some("Dorb1201"), Some("Someone@Example.com"));
        assert!(filter.may_have_username("dorb1201"));
        assert!(filter.may_have_email("someone@example.COM"));
    }
}
