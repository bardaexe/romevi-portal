// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Housekeeping, once a minute on every instance: every feature's `CLEANUP` steps, then the rate
//! limits' and the skipped writes' shrink. Each step is an idempotent delete, so instances
//! running it at the same time do no harm. The steps are the features'; this only collects and
//! runs them.

use std::time::Duration;

use crate::features::{accounts, hosting, oauth, profile_sharing, reports};
use crate::identity::{audit, session};
use crate::state::AppState;

/// Every owner's steps: (what, the delete).
const STEPS: &[&[(&str, &str)]] = &[
    session::CLEANUP,
    audit::CLEANUP,
    accounts::CLEANUP,
    oauth::CLEANUP,
    hosting::CLEANUP,
    profile_sharing::CLEANUP,
    reports::CLEANUP,
];

pub async fn run(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        for steps in STEPS {
            for &(name, sql) in *steps {
                if let Err(error) = sqlx::query(sql).execute(&state.db).await {
                    tracing::warn!(%error, step = name, "cleanup failed");
                }
            }
        }
        state.limits.shrink();
        state.sessions_touched.shrink();
        state.friends_seen.shrink();
        state.presence_written.shrink();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_a_delete_with_a_name() {
        let steps: Vec<_> = STEPS.iter().copied().flatten().collect();
        assert_eq!(steps.len(), 12, "the twelve steps of before the move");
        for (name, sql) in steps {
            assert!(!name.is_empty());
            assert!(sql.starts_with("DELETE FROM "), "{name}: {sql}");
        }
    }
}
