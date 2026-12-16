// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Writes that would only repeat what is stored are skipped in memory (`platform::recent`):
//! the first one is made, the next inside the window is not, and what they stand for holds.

use crate::support::*;

/// O1: a session's use is written once per five minutes, without a query in between.
pub async fn sessions_are_touched_once(env: &Env) {
    let db = &env.state.db;
    verified(
        env,
        "10.0.12.1",
        "quiet_session",
        "quiet_session@example.com",
    )
    .await;
    // A new session, made to look unused for ten minutes before its first request.
    let mut c = Client::new(env, "10.0.12.1");
    let r = c
        .post(
            "/api/v1/auth/login",
            json!({ "login": "quiet_session", "password": "a long enough password" }),
        )
        .await;
    assert!(r.status.is_success(), "{}", r.body);
    let newest = "(SELECT s.id FROM sessions s JOIN users u ON u.id = s.user_id \
                  WHERE u.username = 'quiet_session' ORDER BY s.id DESC LIMIT 1)";
    let back = format!(
        "UPDATE sessions SET last_seen_at = now() - interval '10 minutes' WHERE id = {newest}"
    );
    let fresh = format!(
        "SELECT last_seen_at > now() - interval '1 minute' FROM sessions WHERE id = {newest}"
    );
    sqlx::query(&back).execute(db).await.unwrap();
    assert_eq!(c.get("/api/v1/auth/me").await.status, StatusCode::OK);
    let written: bool = sqlx::query_scalar(&fresh).fetch_one(db).await.unwrap();
    assert!(written, "the first request records the session's use");
    sqlx::query(&back).execute(db).await.unwrap();
    assert_eq!(c.get("/api/v1/auth/me").await.status, StatusCode::OK);
    let written: bool = sqlx::query_scalar(&fresh).fetch_one(db).await.unwrap();
    assert!(
        !written,
        "a second request inside five minutes writes nothing"
    );
}
