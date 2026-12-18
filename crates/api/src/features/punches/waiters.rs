// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The servers waiting on this instance for punches, so a punch made here answers at once.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tokio::sync::Notify;
use uuid::Uuid;

/// One bell per server that is waiting.
#[derive(Default)]
pub struct Waiters(Mutex<HashMap<Uuid, Arc<Notify>>>);

impl Waiters {
    /// The server's bell, rung by [`Waiters::ring`].
    pub(super) fn listen(&self, server: Uuid) -> Arc<Notify> {
        let mut bells = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        Arc::clone(bells.entry(server).or_default())
    }

    /// Wakes the server's waiting requests, if any.
    pub(super) fn ring(&self, server: Uuid) {
        let bells = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(bell) = bells.get(&server) {
            bell.notify_waiters();
        }
    }

    /// Gives a bell back; bells nobody listens to are forgotten.
    pub(super) fn done(&self, bell: Arc<Notify>) {
        drop(bell);
        let mut bells = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        bells.retain(|_, bell| Arc::strong_count(bell) > 1);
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
        assert!(waiters.0.lock().unwrap().is_empty());
    }
}
