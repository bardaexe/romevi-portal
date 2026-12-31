// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Housekeeping on every instance: every feature's `CLEANUP` steps, then the rate limits' and
//! the skipped writes' shrink. Each step is an idempotent delete, so instances running it at the
//! same time do no harm. The steps are the features'; this only collects and runs them.
//!
//! Every read leaves expired rows out by itself, so the deletes only reclaim space: they run
//! once every [`SWEEP_EVERY`] minutes, all in one statement. The in-memory shrinks run every
//! minute.

use std::time::Duration;

use crate::features::{
    accounts, hosting, mod_blocks, oauth, panel, profile_sharing, punches, reports, whitelist,
};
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
    mod_blocks::CLEANUP,
    panel::CLEANUP,
    whitelist::CLEANUP,
];

/// Minutes between two rounds of deletes. Every read leaves expired rows out by itself, so the
/// deletes only reclaim space.
pub const SWEEP_EVERY: u64 = 60;

/// Every step, in order: (what, the delete).
fn steps() -> impl Iterator<Item = (&'static str, &'static str)> {
    STEPS.iter().flat_map(|steps| steps.iter().copied())
}

/// Every step's delete in one statement: `WITH step_0 AS (<delete>), step_1 AS (...) SELECT 1`.
/// A data-changing `WITH` part runs whether or not it is read, and each step deletes from a
/// table of its own.
fn statement() -> String {
    let parts: Vec<String> = steps()
        .enumerate()
        .map(|(index, (_, sql))| format!("step_{index} AS ({sql})"))
        .collect();
    format!("WITH {} SELECT 1", parts.join(", "))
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

/// One round at minute `tick` (0 is the first): every [`SWEEP_EVERY`] minutes the deletes, in
/// one statement; when the database refuses it, one by one, so one bad step neither hides nor
/// blocks the others (when the database cannot be reached, not: they would fail the same way).
/// Then the in-memory shrinks.
pub async fn sweep(state: &AppState, tick: u64) {
    if tick.is_multiple_of(SWEEP_EVERY)
        && let Err(error) = sqlx::query(&statement()).execute(&state.db).await
    {
        tracing::warn!(%error, "cleanup failed");
        if matches!(error, sqlx::Error::Database(_)) {
            sweep_each(state).await;
        }
    }
    state.limits.shrink();
    state.sessions_touched.shrink();
    state.leases_known.shrink();
    state.panel.shrink();
    state.panel_downloads.shrink();
}

/// Every step's delete alone, each failure a warning of its own.
async fn sweep_each(state: &AppState) {
    for (name, sql) in steps() {
        if let Err(error) = sqlx::query(sql).execute(&state.db).await {
            tracing::warn!(%error, step = name, "cleanup step failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_a_delete_with_a_name() {
        let steps: Vec<_> = steps().collect();
        // The twelve steps of before the move, the punches', the blocked mods', the panel's and the
        // whitelists'.
        assert_eq!(steps.len(), 17);
        for (name, sql) in steps {
            assert!(!name.is_empty());
            assert!(sql.starts_with("DELETE FROM "), "{name}: {sql}");
        }
    }

    #[test]
    fn the_statement_holds_every_step() {
        let statement = statement();
        assert!(
            statement.starts_with("WITH step_0 AS (DELETE FROM "),
            "{statement}"
        );
        for (index, (name, sql)) in steps().enumerate() {
            assert!(
                statement.contains(&format!("step_{index} AS ({sql})")),
                "{name}"
            );
        }
    }
}
