// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn support_and_admin(env: &Env) {
    let mut user = verified(env, "10.0.5.1", "needshelp", "help@example.com").await;
    let ticket_response = user
        .post(
            "/api/v1/support/tickets",
            json!({ "subject": "Server not listed", "category": "server", "body": "Help please" }),
        )
        .await;
    assert_eq!(
        ticket_response.status,
        StatusCode::CREATED,
        "{}",
        ticket_response.body
    );
    let ticket = ticket_response.body["id"].as_str().unwrap().to_owned();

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
    let response = staff
        .post(
            &format!("/api/v1/support/tickets/{ticket}/messages"),
            json!({ "body": "On it." }),
        )
        .await;
    assert_eq!(response.body["status"], "answered");
    let seen = user.get(&format!("/api/v1/support/tickets/{ticket}")).await;
    assert_eq!(seen.body["messages"][1]["staff"], true);
    assert_eq!(
        seen.body["messages"][1]["author"],
        Value::Null,
        "staff names stay private"
    );

    // Admin: only for admins.
    assert_eq!(
        staff.get("/api/v1/admin/users").await.status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'helper'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let users = staff.get("/api/v1/admin/users?q=needs").await;
    assert_eq!(users.status, StatusCode::OK, "{}", users.body);
    let uid = users.body[0]["id"].as_str().unwrap().to_owned();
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
