// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn accounts(env: &Env) {
    let mut a = register(env, "10.0.0.1", "dorb1201", "first@example.com").await;
    let me = a.get("/api/v1/auth/me").await;
    assert_eq!(me.body["user"]["username"], "dorb1201");
    assert_eq!(me.body["user"]["email_verified_at"], Value::Null);

    // Username and email are each unique on their own, case-insensitively.
    let mut b = Client::new(env, "10.0.0.2");
    let body = |u: &str, e: &str| json!({ "username": u, "email": e, "nickname": "x", "password": "a long enough password", "adult": true });
    let r = b
        .post(
            "/api/v1/auth/register",
            body("DORB1201", "other@example.com"),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::CONFLICT, "username_taken")
    );
    let r = b
        .post(
            "/api/v1/auth/register",
            body("someone_else", "FIRST@example.com"),
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "email_taken"));

    // The availability check (bloom filter, confirmed in the database).
    let r = b
        .get("/api/v1/auth/availability?username=Dorb1201&email=first@example.com")
        .await;
    assert_eq!(r.body, json!({ "username": false, "email": false }));
    let r = b
        .get("/api/v1/auth/availability?username=free_name&email=free@example.com")
        .await;
    assert_eq!(r.body, json!({ "username": true, "email": true }));

    // Sign out, then in with the username or the email; wrong passwords are refused.
    assert_eq!(
        a.post("/api/v1/auth/logout", json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "dorb1201", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "nobody", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "First@Example.com", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        a.get("/api/v1/auth/me").await.body["user"]["username"],
        "dorb1201"
    );

    // Sessions: list, and the cookie is HttpOnly + Secure + __Host-.
    let s = a.get("/api/v1/account/sessions").await;
    assert_eq!(
        s.body
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["current"] == true)
            .count(),
        1
    );
    let cookie = r.headers.get("set-cookie").unwrap().to_str().unwrap();
    assert!(
        cookie.starts_with("__Host-romevi_session=")
            && cookie.contains("HttpOnly")
            && cookie.contains("Secure")
    );

    // Weak passwords and bad names are refused.
    let r = b.post("/api/v1/auth/register", json!({ "username": "ab", "email": "x@example.com", "nickname": "x", "password": "a long enough password", "adult": true })).await;
    assert_eq!(r.code(), "invalid_username");
    let r = b.post("/api/v1/auth/register", json!({ "username": "newuser", "email": "x@example.com", "nickname": "x", "password": "short", "adult": true })).await;
    assert_eq!(r.code(), "weak_password");

    // Adults only: sign-up needs "I am 18 or older", and nothing is created without it.
    let mut c = Client::new(env, "10.0.0.3");
    let person = json!({ "username": "grown_up", "email": "grown@example.com", "nickname": "Grown", "password": "a long enough password" });
    for adult in [None, Some(json!(false))] {
        let mut attempt = person.clone();
        if let Some(adult) = adult {
            attempt["adult"] = adult;
        }
        let r = c.post("/api/v1/auth/register", attempt).await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "age_not_confirmed"),
            "{}",
            r.body
        );
        assert!(r.body["error"]["message"].as_str().unwrap().contains("18"));
    }
    assert_eq!(c.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let none: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = 'grown_up'")
            .fetch_optional(&env.state.db)
            .await
            .unwrap();
    assert!(none.is_none());
    let mut attempt = person.clone();
    attempt["adult"] = json!(true);
    let r = c.post("/api/v1/auth/register", attempt).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(
        c.get("/api/v1/auth/me").await.body["user"]["username"],
        "grown_up"
    );
    // When it was confirmed is kept; accounts from before the question keep null and still sign in.
    let (confirmed,): (bool,) = sqlx::query_as(
        "SELECT adult_confirmed_at BETWEEN now() - interval '1 minute' AND now() FROM users WHERE username = 'grown_up'",
    )
    .fetch_one(&env.state.db)
    .await
    .unwrap();
    assert!(confirmed);
    sqlx::query("UPDATE users SET adult_confirmed_at = NULL WHERE username = 'grown_up'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let mut d = Client::new(env, "10.0.0.4");
    let r = d
        .post(
            "/api/v1/auth/login",
            json!({ "login": "grown_up", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}
