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
//! `users`). If the listener's connection drops, notifications may be lost, so the filters are
//! rebuilt from the table after every reconnect, and every few hours anyway (filters cannot
//! forget a name, and a rebuild also grows them).

use std::hash::BuildHasher;
use std::sync::RwLock;
use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgListener;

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
        let capacity = capacity.max(1024);
        // m = -n ln p / (ln 2)^2 with p = 0.001: about 14.4 bits an item; k = 10.
        let bits = capacity.saturating_mul(15).div_ceil(64);
        Self {
            bits: vec![0; bits],
            hashes: 10,
            capacity,
            count: 0,
            keys: std::collections::hash_map::RandomState::new(),
        }
    }

    fn positions(&self, item: &str) -> impl Iterator<Item = usize> + use<> {
        let h1 = self.keys.hash_one(item);

        let h2 = self.keys.hash_one((item, 0x9e37_79b9u32)) | 1;
        let m = (self.bits.len() * 64) as u64;
        (0..u64::from(self.hashes)).map(move |i| (h1.wrapping_add(i.wrapping_mul(h2)) % m) as usize)
    }

    pub fn insert(&mut self, item: &str) {
        for p in self.positions(item).collect::<Vec<_>>() {
            self.bits[p / 64] |= 1 << (p % 64);
        }
        self.count += 1;
    }

    pub fn may_contain(&self, item: &str) -> bool {
        self.positions(item)
            .all(|p| self.bits[p / 64] & (1 << (p % 64)) != 0)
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
        let mut f = self.filters.write().unwrap_or_else(|e| e.into_inner());
        if let Some(u) = username {
            f.usernames.insert(&normalise(u));
        }
        if let Some(e) = email {
            f.emails.insert(&normalise(e));
        }
    }

    pub fn may_have_username(&self, username: &str) -> bool {
        let f = self.filters.read().unwrap_or_else(|e| e.into_inner());
        f.usernames.may_contain(&normalise(username))
    }

    pub fn may_have_email(&self, email: &str) -> bool {
        let f = self.filters.read().unwrap_or_else(|e| e.into_inner());
        f.emails.may_contain(&normalise(email))
    }

    fn full(&self) -> bool {
        let f = self.filters.read().unwrap_or_else(|e| e.into_inner());
        f.usernames.full() || f.emails.full()
    }

    /// Rebuilds both filters from the table, sized for twice the current count.
    pub async fn reload(&self, db: &PgPool) -> anyhow::Result<()> {
        use futures::TryStreamExt;
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
            .fetch_one(db)
            .await?;
        let capacity = (count as usize).saturating_mul(2).max(100_000);
        let mut fresh = Filters {
            usernames: Bloom::new(capacity),
            emails: Bloom::new(capacity),
        };
        let mut rows = sqlx::query_as::<_, (String, Option<String>)>(
            "SELECT lower(username::text), lower(email::text) FROM users",
        )
        .fetch(db);
        while let Some((username, email)) = rows.try_next().await? {
            fresh.usernames.insert(&username);
            if let Some(email) = email {
                fresh.emails.insert(&email);
            }
        }
        // Names added while the rebuild read the table arrive by notification afterwards, or
        // were already read: both filters only ever gain names, so nothing is lost.
        *self.filters.write().unwrap_or_else(|e| e.into_inner()) = fresh;
        tracing::info!(count, "name filters rebuilt");
        Ok(())
    }
}

#[derive(serde::Deserialize)]
struct Announcement {
    username: Option<String>,
    email: Option<String>,
}

/// Keeps `filter` in step with the table, forever.
pub async fn follow(filter: std::sync::Arc<NameFilter>, db: PgPool) {
    loop {
        if let Err(error) = follow_once(&filter, &db).await {
            tracing::warn!(%error, "name filter listener failed; retrying");
        }
        tokio::time::sleep(Duration::from_secs(5)).await;
    }
}

async fn follow_once(filter: &NameFilter, db: &PgPool) -> anyhow::Result<()> {
    let mut listener = PgListener::connect_with(db).await?;
    listener.listen("romevi_names").await?;
    filter.reload(db).await?;
    let mut rebuild = tokio::time::interval(Duration::from_secs(6 * 3600));
    rebuild.tick().await;
    loop {
        tokio::select! {
            message = listener.try_recv() => match message? {
                Some(n) => {
                    if let Ok(a) = serde_json::from_str::<Announcement>(n.payload()) {
                        filter.add(a.username.as_deref(), a.email.as_deref());
                    }
                    if filter.full() {
                        filter.reload(db).await?;
                    }
                }
                // The connection dropped (the listener reconnects): anything sent meanwhile
                // was missed.
                None => filter.reload(db).await?,
            },
            _ = rebuild.tick() => filter.reload(db).await?,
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
