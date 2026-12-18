// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// Where the joining player's launcher is: a public address, so its punches are taken.
const PLAYER_IP: &str = "93.184.216.34";
/// Where the game server's heartbeats come from when it is seen at a public address.
const SERVER_IP: &str = "93.184.216.40";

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

/// The server as the public list shows it now, if it does.
async fn in_list(env: &Env, server_id: &str) -> Option<Value> {
    romevi_portal_api::features::listing::changed(&env.state).await;
    let mut anyone = Client::new(env, "10.0.21.9");
    let list = anyone.get("/api/v1/public/servers").await.body;
    list["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|server| server["id"] == server_id)
        .cloned()
}

/// Hole punching: a server the probe cannot reach is listed when its router can be punched
/// through, players ask for a punch, and the server takes each once.
pub async fn punches_for_listed_servers(env: &Env) {
    let mut owner = verified(env, "10.0.21.1", "puncher", "puncher@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let server = server_id.parse::<uuid::Uuid>().unwrap();

    // Reached by the probe: listed at its own port, no punch.
    let listed = in_list(env, &server_id).await.expect("reached and listed");
    assert_eq!(
        (listed["port"].as_u64(), listed["punch"].as_bool()),
        (Some(46060), Some(false))
    );

    // Not reached, and no port outside: not listed, and no punches.
    sqlx::query("UPDATE server_leases SET reachable_at = NULL WHERE server_id = $1")
        .bind(server)
        .execute(&env.state.db)
        .await
        .unwrap();
    assert!(in_list(env, &server_id).await.is_none());
    let (_browser, mut player, _) = launcher_player(env, "joiner", PLAYER_IP).await;
    let ask = |address: &str| json!({ "server_id": server_id, "address": address });
    let response = player
        .post("/api/v1/launcher/punches", ask("93.184.216.34:51000"))
        .await;
    assert_eq!(response.code(), "not_listed");

    // A port outside named from an address that is not public is not taken.
    let response = heartbeat(&mut game, instance, json!({ "outside_port": 61000 })).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(in_list(env, &server_id).await.is_none());

    // Behind a router players can punch through: listed at the port outside, with punch.
    let mut seen_outside = Client::new(env, SERVER_IP);
    seen_outside.auth = game.auth.clone();
    let response = heartbeat(
        &mut seen_outside,
        instance,
        json!({ "outside_port": 61000 }),
    )
    .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let listed = in_list(env, &server_id)
        .await
        .expect("punchable and listed");
    assert_eq!(
        (listed["port"].as_u64(), listed["punch"].as_bool()),
        (Some(61000), Some(true))
    );
    let mut anyone = Client::new(env, "10.0.21.9");
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}"))
        .await
        .body;
    assert_eq!(
        (page["port"].as_u64(), page["punch"].as_bool()),
        (Some(61000), Some(true))
    );

    // Punches: the player's own public address only.
    for wrong in [
        "93.184.216.35:51000",
        "192.168.1.4:51000",
        "93.184.216.34:0",
    ] {
        let response = player.post("/api/v1/launcher/punches", ask(wrong)).await;
        assert_eq!(response.code(), "invalid_address", "{wrong}");
    }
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

    // A heartbeat without the port outside (the router changed): off the list again.
    heartbeat(&mut game, instance, json!({})).await;
    assert!(in_list(env, &server_id).await.is_none());
    let response = player
        .post("/api/v1/launcher/punches", ask("93.184.216.34:51002"))
        .await;
    assert_eq!(response.code(), "not_listed");
}

/// Two API instances: a server's request held on one is answered at once when the player asks
/// through the other (the punch's notification), and, while the notification connections are
/// down, by reading the database again every few seconds.
pub async fn punches_cross_instances(env: &Env) {
    let mut owner = verified(env, "10.0.21.11", "far_puncher", "far_puncher@example.com").await;
    let (game, instance, server_id) = running_server(env, &mut owner).await;
    let other = second_instance(env).await;
    env.state.notices.ready().await;
    other.state.notices.ready().await;
    let mut game_on_other = Client::new(&other, &game.ip);
    game_on_other.auth = game.auth.clone();
    let (_browser, mut player, _) = launcher_player(env, "far_joiner", PLAYER_IP).await;
    let ask = |address: &str| json!({ "server_id": server_id, "address": address });

    // Live: the notification wakes the other instance's request.
    let started = std::time::Instant::now();
    let (held, asked) = tokio::join!(punches(&mut game_on_other, instance, 10), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        player
            .post("/api/v1/launcher/punches", ask("93.184.216.34:52000"))
            .await
    });
    assert_eq!(asked.status, StatusCode::ACCEPTED, "{}", asked.body);
    assert_eq!(held.status, StatusCode::OK, "{}", held.body);
    assert_eq!(held.body["punches"][0]["address"], "93.184.216.34:52000");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));

    // The notification connections cut: both instances poll the database instead.
    sqlx::query(
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
         WHERE datname = current_database() AND pid <> pg_backend_pid() AND query LIKE 'LISTEN%'",
    )
    .execute(&env.state.db)
    .await
    .unwrap();
    let (here, there) = (&env.state.notices, &other.state.notices);
    assert!(
        eventually(move || async move { !here.live() && !there.live() }).await,
        "both instances noticed the lost connection"
    );
    let started = std::time::Instant::now();
    let (held, asked) = tokio::join!(punches(&mut game_on_other, instance, 10), async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        player
            .post("/api/v1/launcher/punches", ask("93.184.216.34:52001"))
            .await
    });
    assert_eq!(asked.status, StatusCode::ACCEPTED, "{}", asked.body);
    assert_eq!(held.body["punches"][0]["address"], "93.184.216.34:52001");
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    // The connections come back by themselves.
    env.state.notices.ready().await;
    other.state.notices.ready().await;
}
