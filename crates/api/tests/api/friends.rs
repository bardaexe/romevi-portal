// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

pub async fn friends_and_reports(env: &Env) {
    let mut ana = verified(env, "10.0.11.1", "ana", "ana@example.com").await;
    // Without Stream, messages are off.
    assert_eq!(
        ana.get("/api/v1/chat/token").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let mut ben = verified(env, "10.0.11.2", "ben", "ben@example.com").await;
    let mut cat = verified(env, "10.0.11.3", "cat", "cat@example.com").await;
    let ben_id = ben.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let ana_id = ana.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // A request, then acceptance.
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "nobody" }))
            .await
            .code(),
        "unknown_player"
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ana" }))
            .await
            .code(),
        "self"
    );
    let response = ana
        .post("/api/v1/friends/requests", json!({ "username": "@Ben" }))
        .await;
    assert_eq!(response.body["status"], "requested", "{}", response.body);
    assert_eq!(
        ana.get("/api/v1/friends").await.body["outgoing"][0]["username"],
        "ben"
    );
    let theirs = ben.get("/api/v1/friends").await;
    assert_eq!(theirs.body["incoming"][0]["username"], "ana");
    assert_eq!(
        ben.post(&format!("/api/v1/friends/{ana_id}/accept"), json!({}))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .code(),
        "already_friends"
    );

    // Two people asking each other become friends.
    cat.post("/api/v1/friends/requests", json!({ "username": "ana" }))
        .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "cat" }))
            .await
            .body["status"],
        "friends"
    );
    assert_eq!(
        ana.get("/api/v1/friends").await.body["friends"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // Ben plays on a listed server: Ana sees which one.
    let mut owner = verified(env, "10.0.11.4", "hoster", "hoster@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let response = game
        .post("/api/v1/game/heartbeat", json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [ben_id, "not-an-id"] }))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let list = ana.get("/api/v1/friends").await.body;
    let first = &list["friends"][0];
    assert_eq!(
        (first["username"].as_str(), first["playing"].as_bool()),
        (Some("ben"), Some(true)),
        "playing friends first"
    );
    assert_eq!(
        (
            first["server"]["id"].as_str(),
            first["server"]["name"].as_str()
        ),
        (Some(server_id.as_str()), Some("My label"))
    );
    assert_eq!(list["friends"][1]["server"], Value::Null);
    // Online: playing, or read the friends list lately (Ben has; Cat has not).
    assert_eq!(first["online"], true);
    assert_eq!(
        (
            list["friends"][1]["username"].as_str(),
            list["friends"][1]["online"].as_bool()
        ),
        (Some("cat"), Some(false))
    );
    // Unlisted: playing, but where stays private. Leaving clears it.
    owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": false })),
        )
        .await;
    let first = ana.get("/api/v1/friends").await.body["friends"][0].clone();
    assert_eq!(
        (first["playing"].as_bool(), first["server"].clone()),
        (Some(true), Value::Null)
    );
    game.post(
        "/api/v1/game/heartbeat",
        json!({ "instance_id": instance, "players": 0, "max_players": 8, "accounts": [] }),
    )
    .await;
    let ben_now = ana.get("/api/v1/friends").await.body["friends"][0].clone();
    assert_eq!(
        (ben_now["playing"].as_bool(), ben_now["online"].as_bool()),
        (Some(false), Some(true)),
        "still online: Ben read the list a moment ago"
    );

    // Removing, then blocking: no requests either way until unblocked.
    assert_eq!(
        ana.call(Method::DELETE, &format!("/api/v1/friends/{ben_id}"), None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ana.call(
            Method::PUT,
            &format!("/api/v1/friends/{ben_id}/block"),
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ben.post("/api/v1/friends/requests", json!({ "username": "ana" }))
            .await
            .code(),
        "cannot_add"
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .code(),
        "blocked"
    );
    assert_eq!(
        ana.get("/api/v1/friends").await.body["blocked"][0]["username"],
        "ben"
    );
    ana.call(
        Method::DELETE,
        &format!("/api/v1/friends/{ben_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .body["status"],
        "requested"
    );

    // Reports reach staff, once per open report.
    let report = json!({ "kind": "player", "target": ben_id, "reason": "cheating", "details": "Flying cars." });
    assert_eq!(
        ana.post("/api/v1/reports", report.clone()).await.status,
        StatusCode::ACCEPTED
    );
    assert_eq!(
        ana.post("/api/v1/reports", report).await.status,
        StatusCode::ACCEPTED
    );
    let response = ana
        .post(
            "/api/v1/reports",
            json!({ "kind": "player", "target": ben_id, "reason": "made_up" }),
        )
        .await;
    assert_eq!(response.code(), "invalid_reason");
    owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": true })),
        )
        .await;
    let response = cat
        .post(
            "/api/v1/reports",
            json!({ "kind": "server", "target": server_id, "reason": "scam" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);
    assert_eq!(
        cat.get("/api/v1/reports/staff").await.status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'cat'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let queue = cat.get("/api/v1/reports/staff").await.body;
    assert_eq!(queue.as_array().unwrap().len(), 2, "{queue}");
    assert_eq!(
        (queue[1]["kind"].as_str(), queue[1]["target_name"].as_str()),
        (Some("player"), Some("ben"))
    );
    let id = queue[0]["id"].as_str().unwrap();
    assert_eq!(
        cat.post(&format!("/api/v1/reports/{id}/close"), json!({}))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        cat.get("/api/v1/reports/staff")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cat.get("/api/v1/reports/staff?closed=true")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
