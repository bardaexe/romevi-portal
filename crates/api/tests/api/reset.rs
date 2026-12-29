// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn email_and_password_reset(env: &Env) {
    let mut client = register(env, "10.0.1.1", "resetme", "reset@example.com").await;
    let token = last_link(env, "reset@example.com");
    assert_eq!(
        client
            .post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    // Single use.
    assert_eq!(
        client
            .post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .code(),
        "invalid_token"
    );
    assert!(client.get("/api/v1/auth/me").await.body["user"]["email_verified_at"].is_string());

    let mut other = Client::new(env, "10.0.1.2");
    // Unknown addresses look the same as known ones.
    assert_eq!(
        other
            .post(
                "/api/v1/auth/password/forgot",
                json!({ "email": "nobody@example.com" })
            )
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        other
            .post(
                "/api/v1/auth/password/forgot",
                json!({ "email": "reset@example.com" })
            )
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let token = last_link(env, "reset@example.com");
    let response = other
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    // Every session ended.
    assert_eq!(
        client.get("/api/v1/auth/me").await.body["user"],
        Value::Null
    );
    let response = other
        .post(
            "/api/v1/auth/login",
            json!({ "login": "resetme", "password": "a brand new password" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK);
}

/// A reset link works only while the account has the address it went to and the password it had.
pub async fn old_reset_links_end(env: &Env) {
    const PASSWORD: &str = "a long enough password";
    const CHANGED: &str = "another long password";
    let mut client = register(env, "10.0.1.3", "oldlinks", "before@example.com").await;
    let mut other = Client::new(env, "10.0.1.4");

    forgot(&mut other, "before@example.com").await;
    let link = last_link(env, "before@example.com");
    let answer = client
        .post(
            "/api/v1/account/email",
            json!({ "email": "after@example.com", "password": PASSWORD }),
        )
        .await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(refused(&mut other, &link).await, "invalid_token");

    forgot(&mut other, "after@example.com").await;
    let link = last_link(env, "after@example.com");
    let answer = client
        .post(
            "/api/v1/account/password",
            json!({ "current_password": PASSWORD, "new_password": CHANGED }),
        )
        .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    assert_eq!(refused(&mut other, &link).await, "invalid_token");
}

async fn forgot(client: &mut Client<'_>, email: &str) {
    let answer = client
        .post("/api/v1/auth/password/forgot", json!({ "email": email }))
        .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}

/// Why a reset link is refused.
async fn refused(client: &mut Client<'_>, token: &str) -> String {
    client
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await
        .code()
        .to_owned()
}
