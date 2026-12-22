// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Keeping in step with the guard service: who is banned from every server, so that holds while
//! the service is down, and which accounts were deleted, so it forgets them too.

use std::time::Duration;

use axum::http::Method;
use uuid::Uuid;

use super::client::{Failure, Guard};
use super::store::{self, Change};
use crate::platform::error::ApiResult;
use crate::state::AppState;

/// Between two looks.
const EVERY: Duration = Duration::from_secs(60);

/// Follows the service until the process ends. Instances may do it at the same time: a change is
/// written by its number, and an older one never replaces a newer one.
pub async fn follow(state: AppState) {
    let mut tick = tokio::time::interval(EVERY);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        if let Some(guard) = &state.guard
            && let Err(error) = step(&state, guard).await
        {
            tracing::warn!(%error, "could not follow the guard service");
        }
    }
}

/// One look: every change since the last one, then the deletions not passed on yet. While the
/// service is down it does nothing.
pub async fn step(state: &AppState, guard: &Guard) -> anyhow::Result<()> {
    loop {
        let last = store::last_change(&state.db).await?;
        let Ok(answer) = guard.get(&format!("/standings?after={last}")).await else {
            return Ok(());
        };
        let changes: Vec<Change> = serde_json::from_value(answer)?;
        let newest = changes.iter().map(|change| change.number).max();
        store::followed(&state.db, newest.unwrap_or(last), &changes).await?;
        match newest {
            Some(newest) => anyhow::ensure!(newest > last, "the guard service repeats itself"),
            None => break,
        }
    }
    for account in store::deletions(&state.db).await? {
        let path = format!("/accounts/{account}");
        match guard.send(Method::DELETE, &path, Vec::new(), None).await {
            Ok(_) => store::deletion_done(&state.db, account).await?,
            Err(Failure::Unavailable) => return Ok(()),
            Err(Failure::Refused(status, ..)) => {
                anyhow::bail!("the guard service refused a deletion: {status}")
            }
        }
    }
    Ok(())
}

/// The account is about to be deleted: the service is told once it is gone. Nothing is written on a
/// portal that never had the service.
pub async fn account_deleted(state: &AppState, account: Uuid) -> ApiResult<()> {
    store::delete_later(&state.db, account, state.guard.is_some()).await?;
    Ok(())
}
