// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn cross_site_requests_are_refused(env: &Env) {
    let mut client = Client::new(env, "10.0.2.1");
    let body = json!({ "login": "x", "password": "y" }).to_string();
    let no_header = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header("x-real-ip", "10.0.2.1")
        .header("content-type", "application/json")
        .body(Body::from(body.clone()))
        .unwrap();
    assert_eq!(client.send(no_header).await.status, StatusCode::FORBIDDEN);
    let other_origin = client
        .request(Method::POST, "/api/v1/auth/login")
        .header("origin", "https://evil.example")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    assert_eq!(
        client.send(other_origin).await.status,
        StatusCode::FORBIDDEN
    );
    let response = client.get("/api/v1/nothing-here").await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    assert_eq!(
        response.headers.get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(response.headers.get("cache-control").unwrap(), "no-store");
}
