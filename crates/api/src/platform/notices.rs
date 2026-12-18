// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! PostgreSQL's notifications (`LISTEN`/`NOTIFY`) for every feature, on one connection per
//! instance. Triggers announce a change; every instance hears it and drops or wakes what it
//! holds, instead of asking the database again every few seconds.
//!
//! A lost connection costs queries, never correctness: while notifications do not arrive
//! ([`Notices::live`] is false) every feature polls as it would without them, and each time the
//! connection is made again every handler hears [`Notice::Connected`], since anything sent
//! meanwhile was missed. Tries to connect again back off ([`backoff::retry_after`]).

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use futures::future::BoxFuture;
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use tokio::sync::watch;

use super::backoff;

/// What a handler hears.
pub enum Notice {
    /// The connection was made (again): anything announced before may have been missed.
    Connected,
    /// A notification on the handler's channel, with its payload.
    Received(String),
}

/// What a feature does with a notice. An `Err` ends the connection (it is made again).
pub type Handler = Arc<dyn Fn(Notice) -> BoxFuture<'static, anyhow::Result<()>> + Send + Sync>;

/// A feature's channel and its handler.
pub struct Subscription {
    pub channel: &'static str,
    pub handler: Handler,
}

pub struct Notices {
    live: watch::Sender<bool>,
    connections: AtomicU64,
}

impl Default for Notices {
    fn default() -> Self {
        Self::new()
    }
}

impl Notices {
    pub fn new() -> Self {
        Self {
            live: watch::Sender::new(false),
            connections: AtomicU64::new(0),
        }
    }

    /// Whether notifications arrive now. False: every feature polls as before.
    pub fn live(&self) -> bool {
        *self.live.borrow()
    }

    /// How many times the connection was made: anything sent before the latest may be missed.
    pub fn connections(&self) -> u64 {
        self.connections.load(Ordering::Acquire)
    }

    /// Waits until notifications arrive (tests).
    pub async fn ready(&self) {
        let mut live = self.live.subscribe();
        // The sender lives as long as `self`, so the wait ends only when it is live.
        let _ = live.wait_for(|live| *live).await;
    }

    /// Listens for ever, connecting again with [`backoff::retry_after`] after each loss.
    pub async fn run(self: Arc<Self>, db: PgPool, subscriptions: Vec<Subscription>) {
        let mut failures: u32 = 0;
        loop {
            let ended = self.follow(&db, &subscriptions, &mut failures).await;
            self.live.send_replace(false);
            failures = failures.saturating_add(1);
            let wait = backoff::retry_after(failures);
            match ended {
                Ok(()) => tracing::warn!(
                    retry_in = ?wait,
                    "the notification connection closed; features poll until it is back"
                ),
                Err(error) => tracing::warn!(
                    %error,
                    retry_in = ?wait,
                    "the notification connection failed; features poll until it is back"
                ),
            }
            tokio::time::sleep(wait).await;
        }
    }

    /// One connection: listens, tells every handler it is connected, then hands each
    /// notification to its channel's handler until the connection ends (`Ok`) or fails.
    async fn follow(
        &self,
        db: &PgPool,
        subscriptions: &[Subscription],
        failures: &mut u32,
    ) -> anyhow::Result<()> {
        let mut listener = PgListener::connect_with(db).await?;
        // A lost connection must end this one, not be made again silently: the handlers would
        // not learn that notifications were missed.
        listener.eager_reconnect(false);
        listener
            .listen_all(
                subscriptions
                    .iter()
                    .map(|subscription| subscription.channel),
            )
            .await?;
        self.connections.fetch_add(1, Ordering::AcqRel);
        for subscription in subscriptions {
            (subscription.handler)(Notice::Connected).await?;
        }
        self.live.send_replace(true);
        *failures = 0;
        let handlers: HashMap<&str, &Handler> = subscriptions
            .iter()
            .map(|subscription| (subscription.channel, &subscription.handler))
            .collect();
        // `try_recv`, not `recv`: `recv` connects again by itself.
        while let Some(notification) = listener.try_recv().await? {
            if let Some(handler) = handlers.get(notification.channel()) {
                handler(Notice::Received(notification.payload().to_owned())).await?;
            }
        }
        Ok(())
    }
}
