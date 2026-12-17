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
