// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Housekeeping on every instance: every feature's `CLEANUP` steps, then the rate limits' and
//! the skipped writes' shrink. Each step is an idempotent delete, so instances running it at the
//! same time do no harm. The steps are the features'; this only collects and runs them.
//!
//! Steps that keep data for minutes or hours run every minute; those that keep it for days run
//! every [`SLOW_EVERY`] minutes, which deletes the same rows at most that much later.

use std::time::Duration;

use crate::features::{accounts, hosting, oauth, profile_sharing, punches, reports};
use crate::identity::{audit, session};
use crate::state::AppState;

/// Every owner's steps: (what, the delete).
const STEPS: &[&[(&str, &str)]] = &[
    session::CLEANUP,
    audit::CLEANUP,
    accounts::CLEANUP,
    oauth::CLEANUP,
    hosting::CLEANUP,
    punches::CLEANUP,
    profile_sharing::CLEANUP,
    reports::CLEANUP,
];

/// How many minutes apart the steps that keep data for days run.
pub const SLOW_EVERY: u64 = 15;

/// Whether a step keeps its data for days (its delete's interval counts days).
fn keeps_days(sql: &str) -> bool {
    sql.contains(" day'") || sql.contains(" days'")
}

/// The steps due at the minute `tick` (0 is the first): all of them every [`SLOW_EVERY`]
/// minutes, those that keep data for days left out in between.
fn due(tick: u64) -> Vec<(&'static str, &'static str)> {
    let all = tick.is_multiple_of(SLOW_EVERY);
    let mut result = Vec::new();
    for steps in STEPS {
        for &(name, sql) in *steps {
            if all || !keeps_days(sql) {
                result.push((name, sql));
            }
        }
    }
    result
}

pub async fn run(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    let mut minute: u64 = 0;
    loop {
        tick.tick().await;
        sweep(&state, minute).await;
        minute = minute.wrapping_add(1);
    }
}

/// One round: the steps due at minute `tick`, then the in-memory shrinks.
pub async fn sweep(state: &AppState, tick: u64) {
    for (name, sql) in due(tick) {
        if let Err(error) = sqlx::query(sql).execute(&state.db).await {
            tracing::warn!(%error, step = name, "cleanup failed");
        }
    }
    state.limits.shrink();
    state.sessions_touched.shrink();
    state.friends_seen.shrink();
    state.presence_written.shrink();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_a_delete_with_a_name() {
        let steps = due(0);
        // The twelve steps of before the move, and the punches'.
        assert_eq!(steps.len(), 13);
        for (name, sql) in steps {
            assert!(!name.is_empty());
            assert!(sql.starts_with("DELETE FROM "), "{name}: {sql}");
        }
    }

    #[test]
    fn steps_keeping_days_run_every_fifteen_minutes() {
        let names = |tick| {
            due(tick)
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>()
        };
        let mut slow: Vec<_> = names(0)
            .into_iter()
            .filter(|name| !names(1).contains(name))
            .collect();
        slow.sort_unstable();
        assert_eq!(
            slow,
            [
                "audit log",
                "closed reports",
                "email tokens",
                "play sessions",
                "player hours",
                "profile requests"
            ]
        );
        for tick in 1..SLOW_EVERY {
            assert_eq!(names(tick), names(1), "minute {tick}");
        }
        assert_eq!(names(SLOW_EVERY), names(0));
        assert_eq!(names(2 * SLOW_EVERY), names(0));
    }
}
