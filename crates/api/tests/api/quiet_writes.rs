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

/// O2: the friends list in one query per list kind, and its sign of life once a minute.
pub async fn the_friends_list_reads_once(env: &Env) {
    let db = &env.state.db;
    let mut me = verified(env, "10.0.12.2", "quiet_friend", "quiet_friend@example.com").await;
    let mut asker = verified(env, "10.0.12.3", "quiet_asker", "quiet_asker@example.com").await;
    verified(env, "10.0.12.4", "quiet_asked", "quiet_asked@example.com").await;
    let mut blocked = verified(
        env,
        "10.0.12.5",
        "quiet_blocked",
        "quiet_blocked@example.com",
    )
    .await;
    asker
        .post(
            "/api/v1/friends/requests",
            json!({ "username": "quiet_friend" }),
        )
        .await;
    me.post(
        "/api/v1/friends/requests",
        json!({ "username": "quiet_asked" }),
    )
    .await;
    let blocked_id = id_of(&mut blocked).await;
    let r = me
        .call(
            Method::PUT,
            &format!("/api/v1/friends/{blocked_id}/block"),
            None,
        )
        .await;
    assert!(r.status.is_success(), "{}", r.body);

    let list = me.get("/api/v1/friends").await.body;
    let names = |key: &str| -> Vec<String> {
        list[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["username"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("friends"), Vec::<String>::new());
    assert_eq!(names("incoming"), ["quiet_asker"]);
    assert_eq!(names("outgoing"), ["quiet_asked"]);
    assert_eq!(names("blocked"), ["quiet_blocked"]);
    let person = &list["incoming"][0];
    let mut keys: Vec<&str> = person
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["avatar_url", "id", "nickname", "username"]);

    // Read a moment ago: a second read inside the minute writes nothing.
    let seen =
        "SELECT seen_at > now() - interval '1 minute' FROM users WHERE username = 'quiet_friend'";
    assert!(
        sqlx::query_scalar::<_, bool>(seen)
            .fetch_one(db)
            .await
            .unwrap()
    );
    sqlx::query(
        "UPDATE users SET seen_at = now() - interval '10 minutes' WHERE username = 'quiet_friend'",
    )
    .execute(db)
    .await
    .unwrap();
    me.get("/api/v1/friends").await;
    assert!(
        !sqlx::query_scalar::<_, bool>(seen)
            .fetch_one(db)
            .await
            .unwrap()
    );
}
