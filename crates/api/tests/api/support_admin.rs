// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn support_and_admin(env: &Env) {
    let mut user = verified(env, "10.0.5.1", "needshelp", "help@example.com").await;
    let t = user
        .post(
            "/api/v1/support/tickets",
            json!({ "subject": "Server not listed", "category": "server", "body": "Help please" }),
        )
        .await;
    assert_eq!(t.status, StatusCode::CREATED, "{}", t.body);
    let ticket = t.body["id"].as_str().unwrap().to_owned();

    let mut staff = verified(env, "10.0.5.2", "helper", "helper@example.com").await;
    assert_eq!(
        staff.get("/api/v1/support/staff/tickets").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        staff
            .get(&format!("/api/v1/support/tickets/{ticket}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'helper'")
        .execute(&env.state.db)
        .await
        .unwrap();
    assert_eq!(
        staff
            .get("/api/v1/support/staff/tickets")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = staff
        .post(
            &format!("/api/v1/support/tickets/{ticket}/messages"),
            json!({ "body": "On it." }),
        )
        .await;
    assert_eq!(r.body["status"], "answered");
    let seen = user.get(&format!("/api/v1/support/tickets/{ticket}")).await;
    assert_eq!(seen.body["messages"][1]["staff"], true);
    assert_eq!(
        seen.body["messages"][1]["author"],
        Value::Null,
        "staff names stay private"
    );

    // Admin: only for admins; plan changes take effect.
    assert_eq!(
        staff.get("/api/v1/admin/users").await.status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'helper'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = staff
        .call(Method::PUT, "/api/v1/admin/plans/pro", Some(json!({ "name": "Pro", "max_servers": 5, "max_assets": 50, "max_slots": 128, "price_cents": 999 })))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let users = staff.get("/api/v1/admin/users?q=needs").await;
    let uid = users.body[0]["id"].as_str().unwrap().to_owned();
    let r = staff
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "plan_id": "pro" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        user.get("/api/v1/subscription").await.body["plan"]["max_servers"],
        5
    );
    let plans = user.get("/api/v1/plans").await;
    assert_eq!(plans.body.as_array().unwrap().len(), 2);
    // Disabling ends their sessions.
    staff
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "disabled": true })),
        )
        .await;
    assert_eq!(user.get("/api/v1/auth/me").await.body["user"], Value::Null);
}
