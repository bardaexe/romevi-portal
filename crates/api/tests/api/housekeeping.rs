// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;
use romevi_portal_api::app::jobs::{SLOW_EVERY, sweep};

/// O4: every step's delete runs against the real schema, those keeping data for days only every
/// fifteen minutes, and the tables they read have their indexes (migrations 0019 and 0020).
pub async fn housekeeping(env: &Env) {
    let db = &env.state.db;
    for index in [
        "audit_log_created",
        "email_tokens_expires",
        "profile_requests_expires",
        "reports_closed",
    ] {
        let found: bool =
            sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_indexes WHERE indexname = $1)")
                .bind(index)
                .fetch_one(db)
                .await
                .unwrap();
        assert!(found, "index {index}");
    }
    sqlx::query(
        "INSERT INTO audit_log (action, created_at) VALUES \
         ('test.old', now() - interval '401 days'), ('test.kept', now() - interval '399 days')",
    )
    .execute(db)
    .await
    .unwrap();
    let left = || async {
        sqlx::query_scalar::<_, Vec<String>>(
            "SELECT coalesce(array_agg(action ORDER BY action), '{}') FROM audit_log WHERE action LIKE 'test.%'",
        )
        .fetch_one(db)
        .await
        .unwrap()
    };
    // A minute that runs only the short-lived steps leaves it; the fifteenth minute deletes it.
    sweep(&env.state, 1).await;
    assert_eq!(left().await, ["test.kept", "test.old"]);
    sweep(&env.state, SLOW_EVERY).await;
    assert_eq!(left().await, ["test.kept"]);
}
