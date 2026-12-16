// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn cross_site_requests_are_refused(env: &Env) {
    let mut c = Client::new(env, "10.0.2.1");
    let body = json!({ "login": "x", "password": "y" }).to_string();
    let no_header = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header("x-real-ip", "10.0.2.1")
        .header("content-type", "application/json")
        .body(Body::from(body.clone()))
        .unwrap();
    assert_eq!(c.send(no_header).await.status, StatusCode::FORBIDDEN);
    let other_origin = c
        .request(Method::POST, "/api/v1/auth/login")
        .header("origin", "https://evil.example")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    assert_eq!(c.send(other_origin).await.status, StatusCode::FORBIDDEN);
    let r = c.get("/api/v1/nothing-here").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");
}
