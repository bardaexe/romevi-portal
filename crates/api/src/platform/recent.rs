// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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
        let mut seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, done)) = seen.get(&key)
            && *done == value
            && now.saturating_duration_since(*at) < self.window
        {
            return false;
        }
        if seen.len() >= self.max && !seen.contains_key(&key) {
            seen.retain(|_, (at, _)| now.saturating_duration_since(*at) < self.window);
            if seen.len() >= self.max {
                seen.clear();
            }
        }
        seen.insert(key, (now, value));
        true
    }

    /// Forgets a key: its next write is due (the write failed, or what it stood for was undone).
    pub fn forget(&self, key: &K) {
        self.seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(key);
    }

    /// Forgets the keys past their window (housekeeping, `app::jobs`).
    pub fn shrink(&self) {
        let now = Instant::now();
        self.seen
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|_, (at, _)| now.saturating_duration_since(*at) < self.window);
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn a_write_is_due_once_per_window_and_value() {
        let recent = Recent::new(MINUTE, 10);
        let t0 = Instant::now();
        assert!(recent.due_at(1, 'a', t0));
        assert!(!recent.due_at(1, 'a', t0 + Duration::from_secs(59)));
        assert!(
            recent.due_at(1, 'b', t0 + Duration::from_secs(59)),
            "a new value"
        );
        assert!(
            recent.due_at(1, 'b', t0 + Duration::from_secs(120)),
            "past the window"
        );
        assert!(recent.due_at(2, 'b', t0), "keys are apart");
        recent.forget(&2);
        assert!(recent.due_at(2, 'b', t0));
    }

    #[test]
    fn it_stays_within_its_bound() {
        let recent = Recent::new(MINUTE, 3);
        let t0 = Instant::now();
        for key in 0..3 {
            assert!(recent.due_at(key, (), t0));
        }
        // Full of fresh keys: it starts over rather than grow.
        assert!(recent.due_at(3, (), t0));
        assert_eq!(recent.len(), 1);
        // Full with old keys among them: only those go.
        let recent = Recent::new(MINUTE, 3);
        assert!(recent.due_at(0, (), t0));
        assert!(recent.due_at(1, (), t0 + MINUTE));
        assert!(recent.due_at(2, (), t0 + MINUTE));
        assert!(recent.due_at(3, (), t0 + MINUTE));
        assert_eq!(recent.len(), 3);
        assert!(!recent.due_at(1, (), t0 + MINUTE));
    }
}
