// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;
use romevi_portal_api::app::jobs::{SWEEP_EVERY, sweep};

/// O4: every step's delete runs against the real schema, all in one statement once an hour, and
/// the tables they read have their indexes (migrations 0019 and 0020). Expired rows are left out
/// by every read before any delete.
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
    // Expired rows of the short-lived kinds, put in directly: a session, a punch, an OAuth code.
    let mut owner = verified(env, "10.0.19.1", "sweeper", "sweeper@example.com").await;
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Swept" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    let owner_id = id_of(&mut owner).await;
    for insert in [
        "INSERT INTO sessions (id, token_hash, user_id, expires_at) \
         VALUES (gen_random_uuid(), sha256(convert_to('swept session', 'UTF8')), $1::uuid, now() - interval '1 minute')",
        "INSERT INTO server_punches (id, server_id, user_id, address, port, expires_at) \
         VALUES (gen_random_uuid(), $2::uuid, $1::uuid, '93.184.216.34', 51000, now() - interval '1 minute')",
        "INSERT INTO oauth_codes (code_hash, client_id, user_id, challenge, redirect_uri, scope, expires_at) \
         VALUES (sha256(convert_to('swept code', 'UTF8')), 'swept', $1::uuid, repeat('a', 43), \
             'http://127.0.0.1/callback', 'profile', now() - interval '1 minute')",
    ] {
        sqlx::query(insert)
            .bind(&owner_id)
            .bind(&server_id)
            .execute(db)
            .await
            .unwrap();
    }
    let expired = || async {
        sqlx::query_scalar::<_, i64>(
            "SELECT (SELECT count(*) FROM sessions WHERE expires_at < now()) \
                 + (SELECT count(*) FROM server_punches WHERE expires_at < now()) \
                 + (SELECT count(*) FROM oauth_codes WHERE expires_at < now())",
        )
        .fetch_one(db)
        .await
        .unwrap()
    };

    // A session that ran out a minute ago signs no one in, before any delete.
    sqlx::query(
        "UPDATE sessions SET expires_at = now() - interval '1 minute' \
         WHERE user_id = $1::uuid AND expires_at > now()",
    )
    .bind(&owner_id)
    .execute(db)
    .await
    .unwrap();
    assert_eq!(
        owner.get("/api/v1/servers").await.status,
        StatusCode::UNAUTHORIZED
    );

    // A minute between two rounds deletes nothing; the hour's round deletes it all.
    sweep(&env.state, 1).await;
    assert_eq!(left().await, ["test.kept", "test.old"]);
    assert!(expired().await >= 3, "the three put in are still there");
    sweep(&env.state, SWEEP_EVERY).await;
    assert_eq!(left().await, ["test.kept"]);
    assert_eq!(expired().await, 0);
}
