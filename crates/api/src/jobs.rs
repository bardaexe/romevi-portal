// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Housekeeping, once a minute on every instance. Each step is an idempotent delete, so
//! instances running it at the same time do no harm.

use std::time::Duration;

use crate::state::AppState;

const STEPS: &[(&str, &str)] = &[
    ("sessions", "DELETE FROM sessions WHERE expires_at < now()"),
    (
        "oauth codes",
        "DELETE FROM oauth_codes WHERE expires_at < now()",
    ),
    (
        "oauth access tokens",
        "DELETE FROM oauth_access_tokens WHERE expires_at < now()",
    ),
    (
        "oauth grants",
        "DELETE FROM oauth_grants WHERE expires_at < now()",
    ),
    (
        "email tokens",
        "DELETE FROM email_tokens WHERE expires_at < now() - interval '7 days'",
    ),
    (
        "server leases",
        "DELETE FROM server_leases WHERE expires_at < now() - interval '10 minutes'",
    ),
    (
        "audit log",
        "DELETE FROM audit_log WHERE created_at < now() - interval '400 days'",
    ),
    (
        "player hours",
        "DELETE FROM server_player_hours WHERE hour < now() - interval '2 days'",
    ),
    (
        "presence",
        "DELETE FROM server_presence WHERE seen_at < now() - interval '10 minutes'",
    ),
    (
        "profile requests",
        "DELETE FROM profile_requests WHERE expires_at < now() - interval '1 day'",
    ),
    // A player's newest play session stays: it is where they are.
    (
        "play sessions",
        "DELETE FROM play_sessions p WHERE started_at < now() - interval '2 days' \
         AND EXISTS (SELECT 1 FROM play_sessions n WHERE n.user_id = p.user_id AND n.started_at > p.started_at)",
    ),
    (
        "closed reports",
        "DELETE FROM reports WHERE closed_at < now() - interval '400 days'",
    ),
];

pub async fn run(state: AppState) {
    let mut tick = tokio::time::interval(Duration::from_secs(60));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        for (name, sql) in STEPS {
            if let Err(error) = sqlx::query(sql).execute(&state.db).await {
                tracing::warn!(%error, step = name, "cleanup failed");
            }
        }
        state.limits.shrink();
    }
}
