// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// Where the invited player's launcher is: a public address, so its punches are taken.
const PLAYER_IP: &str = "93.184.216.34";

/// The server's waiting punches, held open up to `wait` seconds.
async fn punches(game: &mut Client<'_>, instance: uuid::Uuid, wait: u64) -> Answer {
    let request = game
        .request(Method::GET, &format!("/api/v1/game/punches?wait={wait}"))
        .header("x-romevi-instance", instance.to_string())
        .body(Body::empty())
        .unwrap();
    game.send(request).await
}

async fn heartbeat(game: &mut Client<'_>, instance: uuid::Uuid, extra: Value) -> Answer {
    let mut body = json!({ "instance_id": instance, "players": 0, "max_players": 8 });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    game.post("/api/v1/game/heartbeat", body).await
}

/// Invite codes and hole punching: a `friends` server leaves the list, its owner makes codes, an
/// invited player resolves one and asks for a punch, and the server takes it once.
pub async fn invites_and_punches(env: &Env) {
    let mut owner = verified(env, "10.0.21.1", "inviter", "inviter@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let server = server_id.parse::<uuid::Uuid>().unwrap();

    // Reach: checked, and only `everyone` is listed.
    let response = heartbeat(&mut game, instance, json!({ "reach": "nobody" })).await;
    assert_eq!(response.code(), "invalid_reach");
    let response = heartbeat(
        &mut game,
        instance,
        json!({ "reach": "friends", "outside_port": 61000 }),
    )
    .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    romevi_portal_api::features::listing::changed(&env.state).await;
    let mut anyone = Client::new(env, "10.0.21.9");
    let list = anyone.get("/api/v1/public/servers").await.body;
    assert!(
        !list.to_string().contains(&server_id),
        "a friends server is not listed: {list}"
    );

    // Codes: 1 to 168 hours, 24 by default.
    for hours in [0, 169] {
        let response = game
            .post(
                "/api/v1/game/invites",
                json!({ "instance_id": instance, "hours": hours }),
            )
            .await;
        assert_eq!(response.code(), "invalid_hours");
    }
    let response = game
        .post("/api/v1/game/invites", json!({ "instance_id": instance }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let code = response.body["code"].as_str().unwrap().to_owned();
    assert_eq!((code.len(), code.matches('-').count()), (14, 2));
    let response = game
        .post(
            "/api/v1/game/invites",
            json!({ "instance_id": uuid::Uuid::new_v4() }),
        )
        .await;
    assert_eq!(response.code(), "lease_lost");

    // Resolving: a wrong code is a plain 404; a good one, typed loosely, leads to the server.
    let (_browser, mut player, _) = launcher_player(env, "invited", PLAYER_IP).await;
    let resolve = "/api/v1/launcher/invites/resolve";
    let response = player
        .post(resolve, json!({ "code": "0000-0000-0000" }))
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let typed = code.to_lowercase().replace('-', " ");
    let invited = player.post(resolve, json!({ "code": typed })).await;
    assert_eq!(invited.status, StatusCode::OK, "{}", invited.body);
    assert_eq!(invited.body["server_id"], server_id);
    assert_eq!(invited.body["name"], "My label");
    assert_eq!(invited.body["address"], "203.0.113.20");
    assert_eq!(invited.body["key"], "ab".repeat(32));
    // Reached by the probe lately: its own port, no punch.
    assert_eq!(
        (
            invited.body["port"].as_u64(),
            invited.body["punch"].as_bool()
        ),
        (Some(46060), Some(false))
    );
    assert!(!invited.body["stun"].as_array().unwrap().is_empty());
    sqlx::query("UPDATE server_leases SET reachable_at = NULL WHERE server_id = $1")
        .bind(server)
        .execute(&env.state.db)
        .await
        .unwrap();
    let invited = player.post(resolve, json!({ "code": code })).await;
    assert_eq!(
        (
            invited.body["port"].as_u64(),
            invited.body["punch"].as_bool()
        ),
        (Some(61000), Some(true)),
        "not reached: the port outside, and punch"
    );

    // Punches: the player's own public address only, and only when invited.
    let ask = |address: &str| json!({ "server_id": server_id, "address": address });
    for wrong in [
        "93.184.216.35:51000",
        "192.168.1.4:51000",
        "93.184.216.34:0",
    ] {
        let response = player.post("/api/v1/launcher/punches", ask(wrong)).await;
        assert_eq!(response.code(), "invalid_address", "{wrong}");
    }
    let (_, mut stranger, _) = launcher_player(env, "uninvited", "93.184.216.40").await;
    let response = stranger
        .post("/api/v1/launcher/punches", ask("93.184.216.40:5000"))
        .await;
    assert_eq!(response.code(), "not_invited");
    let response = player
        .post("/api/v1/launcher/punches", ask("93.184.216.34:51000"))
        .await;
    assert_eq!(response.status, StatusCode::ACCEPTED, "{}", response.body);

    // The server takes each punch once.
    let taken = punches(&mut game, instance, 0).await;
    assert_eq!(taken.status, StatusCode::OK, "{}", taken.body);
    assert_eq!(taken.body["punches"][0]["address"], "93.184.216.34:51000");
    assert_eq!(taken.body["punches"].as_array().unwrap().len(), 1);
    assert!(
        punches(&mut game, instance, 0).await.body["punches"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    // A held request answers as soon as a punch comes.
    let started = std::time::Instant::now();
    let (held, asked) = tokio::join!(punches(&mut game, instance, 10), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        player
            .post("/api/v1/launcher/punches", ask("93.184.216.34:51001"))
            .await
    });
    assert_eq!(asked.status, StatusCode::ACCEPTED);
    assert_eq!(held.body["punches"][0]["address"], "93.184.216.34:51001");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));

    // At most 20 live codes; uninvite ends them all.
    for _ in 1..20 {
        let response = game
            .post("/api/v1/game/invites", json!({ "instance_id": instance }))
            .await;
        assert_eq!(response.status, StatusCode::CREATED);
    }
    let response = game
        .post("/api/v1/game/invites", json!({ "instance_id": instance }))
        .await;
    assert_eq!(response.code(), "too_many_invites");
    let response = game
        .post(
            "/api/v1/game/invites/revoke",
            json!({ "instance_id": instance }),
        )
        .await;
    assert_eq!(response.body["revoked"], 20);
    let response = player.post(resolve, json!({ "code": code })).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND, "revoked");

    // A home server: no codes, old codes lead nowhere, no punches.
    let response = game
        .post("/api/v1/game/invites", json!({ "instance_id": instance }))
        .await;
    let fresh = response.body["code"].as_str().unwrap().to_owned();
    heartbeat(&mut game, instance, json!({ "reach": "home" })).await;
    let response = game
        .post("/api/v1/game/invites", json!({ "instance_id": instance }))
        .await;
    assert_eq!(response.code(), "reach_home");
    let response = player.post(resolve, json!({ "code": fresh })).await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let response = player
        .post("/api/v1/launcher/punches", ask("93.184.216.34:51000"))
        .await;
    assert_eq!(response.code(), "not_invited");
}
