// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The servers waiting on this instance for punches, so a punch made here (or announced by
//! another instance) answers at once, and which servers' punches must be read again.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::Notify;
use uuid::Uuid;

/// The most servers remembered in `taken_in` (and `asked`); past it both start over, which costs
/// each server one extra read.
const SERVERS_MAX: usize = 10_000;

#[derive(Default)]
struct Inner {
    /// One bell per server that is waiting.
    bells: HashMap<Uuid, Arc<Notify>>,
    /// The servers a punch came for since their last read.
    asked: HashSet<Uuid>,
    /// The notification connection's number at each server's last read.
    taken_in: HashMap<Uuid, u64>,
}

#[derive(Default)]
pub struct Waiters(Mutex<Inner>);

impl Waiters {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The server's bell, rung by [`Waiters::ring`].
    pub(super) fn listen(&self, server: Uuid) -> Arc<Notify> {
        Arc::clone(self.inner().bells.entry(server).or_default())
    }

    /// A punch came for the server: its punches must be read, and its waiting requests wake.
    pub(super) fn ring(&self, server: Uuid) {
        let mut inner = self.inner();
        if inner.asked.len() >= SERVERS_MAX && !inner.asked.contains(&server) {
            // Forgetting `taken_in` with it makes every server's next look a read: nothing
            // asked is lost.
            inner.asked.clear();
            inner.taken_in.clear();
        }
        inner.asked.insert(server);
        if let Some(bell) = inner.bells.get(&server) {
            bell.notify_waiters();
        }
    }

    /// Wakes every waiting request (the notification connection came back: punches announced
    /// meanwhile were missed).
    pub(super) fn ring_all(&self) {
        for bell in self.inner().bells.values() {
            bell.notify_waiters();
        }
    }

    /// Whether the server's waiting punches must be read now: no notifications arrive (`live`
    /// false), or one came for it, or none was read since the connection numbered `connection`
    /// was made. Counts as read.
    pub(super) fn must_take(&self, server: Uuid, live: bool, connection: u64) -> bool {
        let mut inner = self.inner();
        let asked = inner.asked.remove(&server);
        if !live {
            return true;
        }
        if inner.taken_in.len() >= SERVERS_MAX && !inner.taken_in.contains_key(&server) {
            inner.taken_in.clear();
        }
        let read_in_this_connection = inner.taken_in.insert(server, connection) == Some(connection);
        asked || !read_in_this_connection
    }

    /// Gives a bell back; bells nobody listens to are forgotten.
    pub(super) fn done(&self, bell: Arc<Notify>) {
        drop(bell);
        self.inner()
            .bells
            .retain(|_, bell| Arc::strong_count(bell) > 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_ring_wakes_the_server_s_waiter_and_idle_bells_go() {
        let waiters = Waiters::default();
        let server = Uuid::now_v7();
        let bell = waiters.listen(server);
        {
            let woken = bell.notified();
            tokio::pin!(woken);
            woken.as_mut().enable();
            waiters.ring(Uuid::now_v7());
            waiters.ring(server);
            tokio::time::timeout(std::time::Duration::from_secs(1), woken)
                .await
                .unwrap();
        }
        waiters.done(bell);
        assert!(waiters.inner().bells.is_empty());
    }

    #[test]
    fn a_take_is_due_once_per_punch_and_connection() {
        let waiters = Waiters::default();
        let server = Uuid::now_v7();
        // No notifications: every look is a read.
        assert!(waiters.must_take(server, false, 0));
        assert!(waiters.must_take(server, false, 0));
        // Live: the first look in a connection reads, the next does not.
        assert!(waiters.must_take(server, true, 1));
        assert!(!waiters.must_take(server, true, 1));
        // A punch came: one read.
        waiters.ring(server);
        assert!(waiters.must_take(server, true, 1));
        assert!(!waiters.must_take(server, true, 1));
        // The connection was made again: one read.
        assert!(waiters.must_take(server, true, 2));
        assert!(!waiters.must_take(server, true, 2));
        // Another server is apart.
        assert!(waiters.must_take(Uuid::now_v7(), true, 2));
    }
}
