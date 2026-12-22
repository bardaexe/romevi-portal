// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;
use romevi_portal_api::identity::terms::TERMS_VERSION;

pub async fn accounts(env: &Env) {
    let mut first = register(env, "10.0.0.1", "dorb1201", "first@example.com").await;
    let me = first.get("/api/v1/auth/me").await;
    assert_eq!(me.body["user"]["username"], "dorb1201");
    assert_eq!(me.body["user"]["email_verified_at"], Value::Null);

    // Username and email are each unique on their own, case-insensitively.
    let mut second = Client::new(env, "10.0.0.2");
    let body = |username: &str, email: &str| json!({ "username": username, "email": email, "nickname": "x", "password": "a long enough password", "adult": true, "terms": TERMS_VERSION });
    let response = second
        .post(
            "/api/v1/auth/register",
            body("DORB1201", "other@example.com"),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "username_taken")
    );
    let response = second
        .post(
            "/api/v1/auth/register",
            body("someone_else", "FIRST@example.com"),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "email_taken")
    );

    // The availability check (bloom filter, confirmed in the database).
    let response = second
        .get("/api/v1/auth/availability?username=Dorb1201&email=first@example.com")
        .await;
    assert_eq!(response.body, json!({ "username": false, "email": false }));
    let response = second
        .get("/api/v1/auth/availability?username=free_name&email=free@example.com")
        .await;
    assert_eq!(response.body, json!({ "username": true, "email": true }));

    // Sign out, then in with the username or the email; wrong passwords are refused.
    assert_eq!(
        first.post("/api/v1/auth/logout", json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(first.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let response = first
        .post(
            "/api/v1/auth/login",
            json!({ "login": "dorb1201", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let response = first
        .post(
            "/api/v1/auth/login",
            json!({ "login": "nobody", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let response = first
        .post(
            "/api/v1/auth/login",
            json!({ "login": "First@Example.com", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(
        first.get("/api/v1/auth/me").await.body["user"]["username"],
        "dorb1201"
    );

    // Sessions: list, and the cookie is HttpOnly + Secure + __Host-.
    let sessions = first.get("/api/v1/account/sessions").await;
    assert_eq!(
        sessions
            .body
            .as_array()
            .unwrap()
            .iter()
            .filter(|session| session["current"] == true)
            .count(),
        1
    );
    let cookie = response
        .headers
        .get("set-cookie")
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        cookie.starts_with("__Host-romevi_session=")
            && cookie.contains("HttpOnly")
            && cookie.contains("Secure")
    );

    // Weak passwords and bad names are refused.
    let response = second.post("/api/v1/auth/register", json!({ "username": "ab", "email": "x@example.com", "nickname": "x", "password": "a long enough password", "adult": true, "terms": TERMS_VERSION })).await;
    assert_eq!(response.code(), "invalid_username");
    let response = second.post("/api/v1/auth/register", json!({ "username": "newuser", "email": "x@example.com", "nickname": "x", "password": "short", "adult": true, "terms": TERMS_VERSION })).await;
    assert_eq!(response.code(), "weak_password");

    // Adults only: sign-up needs "I am 18 or older", and nothing is created without it.
    let mut third = Client::new(env, "10.0.0.3");
    let person = json!({ "username": "grown_up", "email": "grown@example.com", "nickname": "Grown", "password": "a long enough password" });
    for adult in [None, Some(json!(false))] {
        let mut attempt = person.clone();
        if let Some(adult) = adult {
            attempt["adult"] = adult;
        }
        let response = third.post("/api/v1/auth/register", attempt).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::BAD_REQUEST, "age_not_confirmed"),
            "{}",
            response.body
        );
        assert!(
            response.body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("18")
        );
    }
    assert_eq!(third.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let none: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = 'grown_up'")
            .fetch_optional(&env.state.db)
            .await
            .unwrap();
    assert!(none.is_none());
    let mut attempt = person.clone();
    attempt["adult"] = json!(true);
    attempt["terms"] = json!(TERMS_VERSION);
    let response = third.post("/api/v1/auth/register", attempt).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(
        third.get("/api/v1/auth/me").await.body["user"]["username"],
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
    let mut fourth = Client::new(env, "10.0.0.4");
    let response = fourth
        .post(
            "/api/v1/auth/login",
            json!({ "login": "grown_up", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
}

/// A name taken through one instance shows as maybe taken on another at once: the sign-up's
/// notification reaches every instance's filter.
pub async fn names_reach_every_instance(env: &Env) {
    let other = second_instance(env).await;
    env.state.notices.ready().await;
    other.state.notices.ready().await;
    register(
        env,
        "10.0.0.31",
        "everywhere_name",
        "everywhere@example.com",
    )
    .await;
    let names = &other.state.names;
    assert!(
        eventually(move || async move {
            names.may_have_username("everywhere_name")
                && names.may_have_email("everywhere@example.com")
        })
        .await,
        "the other instance heard of the new name"
    );
}
