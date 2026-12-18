// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Writes skipped while their effect is fresh: per key, when a write was last done and with
//! what, so a request inside the window does not repeat it.
//!
//! Per instance and bounded. The SQL behind it keeps its own guard, so a key forgotten here (a
//! full map, another instance) costs one write and nothing else.

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct Recent<K, V = ()> {
    window: Duration,
    max: usize,
    seen: Mutex<HashMap<K, (Instant, V)>>,
}

impl<K: Eq + Hash, V: PartialEq> Recent<K, V> {
    /// Remembers up to `max` keys for `window` each.
    pub fn new(window: Duration, max: usize) -> Self {
        Self {
            window,
            max,
            seen: Mutex::new(HashMap::new()),
        }
    }

    /// Whether the write for `key` with `value` is due: not done with that value inside the
    /// window. When it is due, it counts as done now.
    pub fn due(&self, key: K, value: V) -> bool {
        self.due_at(key, value, Instant::now())
    }

    fn due_at(&self, key: K, value: V, now: Instant) -> bool {
        let mut seen = self.locked();
        if let Some((at, done)) = seen.get(&key)
            && *done == value
            && now.saturating_duration_since(*at) < self.window
        {
            return false;
        }
        self.insert(&mut seen, key, value, now);
        true
    }

    /// Records that what `key` stands for was done now, with `value`.
    pub fn mark(&self, key: K, value: V) {
        self.mark_at(key, value, Instant::now());
    }

    fn mark_at(&self, key: K, value: V, now: Instant) {
        let mut seen = self.locked();
        self.insert(&mut seen, key, value, now);
    }

    /// Whether `key` was marked (or found due) inside the window.
    pub fn fresh(&self, key: &K) -> bool {
        self.fresh_at(key, Instant::now())
    }

    fn fresh_at(&self, key: &K, now: Instant) -> bool {
        self.locked()
            .get(key)
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) < self.window)
    }

    fn locked(&self) -> std::sync::MutexGuard<'_, HashMap<K, (Instant, V)>> {
        self.seen
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Stores `key` as done at `now`, within the bound: when the map is full, the keys past their
    /// window go first, and all of them if that is not enough.
    fn insert(&self, seen: &mut HashMap<K, (Instant, V)>, key: K, value: V, now: Instant) {
        if seen.len() >= self.max && !seen.contains_key(&key) {
            seen.retain(|_, (at, _)| now.saturating_duration_since(*at) < self.window);
            if seen.len() >= self.max {
                seen.clear();
            }
        }
        seen.insert(key, (now, value));
    }

    /// Forgets a key: its next write is due (the write failed, or what it stood for was undone).
    pub fn forget(&self, key: &K) {
        self.locked().remove(key);
    }

    /// Forgets the keys past their window (housekeeping, `app::jobs`).
    pub fn shrink(&self) {
        let now = Instant::now();
        self.locked()
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < self.window);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.locked().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn a_write_is_due_once_per_window_and_value() {
        let recent = Recent::new(MINUTE, 10);
        let started = Instant::now();
        assert!(recent.due_at(1, 'a', started));
        assert!(!recent.due_at(1, 'a', started + Duration::from_secs(59)));
        assert!(
            recent.due_at(1, 'b', started + Duration::from_secs(59)),
            "a new value"
        );
        assert!(
            recent.due_at(1, 'b', started + Duration::from_secs(120)),
            "past the window"
        );
        assert!(recent.due_at(2, 'b', started), "keys are apart");
        recent.forget(&2);
        assert!(recent.due_at(2, 'b', started));
    }

    #[test]
    fn it_stays_within_its_bound() {
        let recent = Recent::new(MINUTE, 3);
        let started = Instant::now();
        for key in 0..3 {
            assert!(recent.due_at(key, (), started));
        }
        // Full of fresh keys: it starts over rather than grow.
        assert!(recent.due_at(3, (), started));
        assert_eq!(recent.len(), 1);
        // Full with old keys among them: only those go.
        let recent = Recent::new(MINUTE, 3);
        assert!(recent.due_at(0, (), started));
        assert!(recent.due_at(1, (), started + MINUTE));
        assert!(recent.due_at(2, (), started + MINUTE));
        assert!(recent.due_at(3, (), started + MINUTE));
        assert_eq!(recent.len(), 3);
        assert!(!recent.due_at(1, (), started + MINUTE));
    }

    #[test]
    fn a_marked_key_is_fresh_for_the_window() {
        let recent = Recent::new(MINUTE, 10);
        let started = Instant::now();
        assert!(!recent.fresh_at(&1, started), "never marked");
        recent.mark_at(1, (), started);
        assert!(recent.fresh_at(&1, started + Duration::from_secs(59)));
        assert!(!recent.fresh_at(&1, started + MINUTE), "past the window");
        assert!(!recent.fresh_at(&2, started), "keys are apart");
        recent.forget(&1);
        assert!(!recent.fresh_at(&1, started), "forgotten");
        // Marking stays within the bound, as a due write does.
        let recent = Recent::new(MINUTE, 2);
        for key in 0..3 {
            recent.mark_at(key, (), started);
        }
        assert_eq!(recent.len(), 1);
        assert!(recent.fresh_at(&2, started));
    }
}
