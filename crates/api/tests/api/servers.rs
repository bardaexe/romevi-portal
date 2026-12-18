// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn servers_and_licenses(env: &Env) {
    let mut unverified = register(env, "10.0.3.1", "unverified", "unverified@example.com").await;
    let response = unverified
        .post("/api/v1/servers", json!({ "name": "Nope" }))
        .await;
    assert_eq!(response.status, StatusCode::FORBIDDEN);

    let mut owner = verified(env, "10.0.3.2", "owner", "owner@example.com").await;
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Leonida RP" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let key = response.body["license_key"].as_str().unwrap().to_owned();
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    assert!(key.starts_with("romevi_sk_"));
    assert_eq!(response.body["server"]["online"], false);
    // The free plan allows one server.
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Second" }))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::PAYMENT_REQUIRED, "plan_limit")
    );

    // The game server starts a session; a second copy with the same key is refused.
    let mut game = Client::new(env, "203.0.113.7");
    game.auth = Some(format!("License {key}"));
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    let session = |id: uuid::Uuid| json!({ "instance_id": id, "port": 30120, "hostname": "Leonida RP", "game_mode": "roleplay", "version": "17", "key": "abababababababababababababababababababababababababababababababab",  "max_players": 500, "page": { "tags": ["RP", "economy"] } });
    let response = game.post("/api/v1/game/session", session(first)).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["max_players"], 32, "capped by the free plan");
    // The owner is named, by the same id their join tickets carry, so the server makes them admin.
    let owner_id = owner.get("/api/v1/auth/me").await.body["user"]["id"].clone();
    assert!(owner_id.is_string());
    assert_eq!(response.body["owner_id"], owner_id);
    let response = game.post("/api/v1/game/session", session(second)).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "license_in_use")
    );
    // The same instance may start again (a restart of its own session).
    assert_eq!(
        game.post("/api/v1/game/session", session(first))
            .await
            .status,
        StatusCode::OK
    );

    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": first, "players": 12, "max_players": 32 }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK);
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": second, "players": 1 }),
        )
        .await;
    assert_eq!(response.code(), "lease_lost");

    // Online, but the portal could not reach it: not listed, and its owner sees why. (The tests'
    // game servers are at documentation addresses, which the portal never connects to.)
    let mut anyone = Client::new(env, "10.0.3.9");
    let mine = probed(&mut owner, &server_id).await;
    assert_eq!(
        (
            mine["online"].as_bool(),
            mine["reachable"].as_bool(),
            mine["probe_error"].as_str(),
            mine["reachable_at"].as_str()
        ),
        (Some(true), Some(false), Some("private address"), None)
    );
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(anyone.get("/api/v1/public/stats").await.body["servers"], 0);
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(
        (page.body["online"].as_bool(), page.body["address"].as_str()),
        (Some(false), None),
        "its page shows it offline"
    );
    // Reached more than three minutes ago: still not listed.
    reached(env, &server_id, 200).await;
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(
        owner
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .body["reachable"],
        false
    );
    reached(env, &server_id, 0).await;
    let mine = owner.get(&format!("/api/v1/servers/{server_id}")).await;
    assert_eq!(mine.body["reachable"], true);
    assert!(mine.body["reachable_at"].is_string());
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(page.body["online"], true);

    // Listed publicly, at the address the request came from.
    let list = anyone.get("/api/v1/public/servers").await;
    assert_eq!(list.body["total"], 1);
    let entry = &list.body["servers"][0];
    assert_eq!(
        (
            entry["address"].as_str(),
            entry["port"].as_i64(),
            entry["players"].as_i64()
        ),
        (Some("203.0.113.7"), Some(30120), Some(12))
    );
    assert_eq!(
        entry["tags"],
        json!([]),
        "a page an older server sends from server.cfg is ignored"
    );
    assert!(
        list.headers
            .get("cache-control")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("max-age")
    );
    assert_eq!(
        anyone.get("/api/v1/public/servers?q=nomatch").await.body["total"],
        0
    );
    let mine = owner.get(&format!("/api/v1/servers/{server_id}")).await;
    assert_eq!(
        (mine.body["online"].as_bool(), mine.body["players"].as_i64()),
        (Some(true), Some(12))
    );

    // A clean stop frees the key at once.
    assert_eq!(
        game.post("/api/v1/game/release", json!({ "instance_id": first }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        game.post("/api/v1/game/session", session(second))
            .await
            .status,
        StatusCode::OK
    );

    // Unlisting hides it; rotating the key cuts the running server off.
    let response = owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": false })),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    let response = owner
        .post(&format!("/api/v1/servers/{server_id}/license"), json!({}))
        .await;
    let new_key = response.body["license_key"].as_str().unwrap().to_owned();
    assert_ne!(new_key, key);
    let response = game
        .post("/api/v1/game/heartbeat", json!({ "instance_id": second }))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::UNAUTHORIZED, "license_invalid")
    );
    game.auth = Some(format!("License {new_key}"));
    assert_eq!(
        game.post("/api/v1/game/heartbeat", json!({ "instance_id": second }))
            .await
            .code(),
        "lease_lost"
    );

    // Another user cannot see or touch it.
    let mut stranger = verified(env, "10.0.3.3", "stranger", "stranger@example.com").await;
    assert_eq!(
        stranger
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let response = stranger
        .call(
            Method::DELETE,
            &format!("/api/v1/servers/{server_id}"),
            None,
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
}

/// The public list follows a change without anyone dropping its copy: the heartbeat's new
/// player count is announced by the database, and the list shows it within a few seconds.
pub async fn the_list_follows_changes_without_a_reset(env: &Env) {
    let mut owner = verified(
        env,
        "10.0.3.21",
        "list_follower",
        "list_follower@example.com",
    )
    .await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    env.state.notices.ready().await;
    let listed = |count: i64| {
        let server_id = server_id.clone();
        async move {
            let mut anyone = Client::new(env, "10.0.3.29");
            let list = anyone.get("/api/v1/public/servers").await.body;
            list["servers"]
                .as_array()
                .unwrap()
                .iter()
                .any(|server| server["id"] == server_id.as_str() && server["players"] == count)
        }
    };
    assert!(listed(0).await, "listed, nobody playing");
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 3, "max_players": 8 }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(
        eventually(|| listed(3)).await,
        "the list shows the new player count"
    );
}
