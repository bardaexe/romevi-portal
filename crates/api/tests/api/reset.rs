// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn email_and_password_reset(env: &Env) {
    let mut a = register(env, "10.0.1.1", "resetme", "reset@example.com").await;
    let token = last_link(env, "reset@example.com");
    assert_eq!(
        a.post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    // Single use.
    assert_eq!(
        a.post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .code(),
        "invalid_token"
    );
    assert!(a.get("/api/v1/auth/me").await.body["user"]["email_verified_at"].is_string());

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
    let r = other
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    // Every session ended.
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = other
        .post(
            "/api/v1/auth/login",
            json!({ "login": "resetme", "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}
