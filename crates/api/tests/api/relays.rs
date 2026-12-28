// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// Where the relayed server's own requests come from: a public address, which must never be
/// stored or listed.
const HOME_IP: &str = "93.184.216.70";
/// The relay the server names, and another it moves to (public, so they are placed).
const RELAY: &str = "93.184.216.80:46060";
const OTHER_RELAY: &str = "93.184.216.81:46061";

/// What the lease row holds: (address, port, relayed, probe error, reached).
async fn lease_row(env: &Env, server_id: &str) -> (String, i32, bool, Option<String>, bool) {
    sqlx::query_as(
        "SELECT host(address), port, relayed, probe_error, reachable_at IS NOT NULL \
         FROM server_leases WHERE server_id = $1::uuid",
    )
    .bind(server_id)
    .fetch_one(&env.state.db)
    .await
    .unwrap()
}

/// A probe ran just now, as far as the lease knows: the next placement waits for the probe
/// loop's round instead of probing at once (and the tests never reach out to a real address).
async fn probed_just_now(env: &Env, server_id: &str) {
    sqlx::query("UPDATE server_leases SET probed_at = now() WHERE server_id = $1::uuid")
        .bind(server_id)
        .execute(&env.state.db)
        .await
        .unwrap();
}

/// The server as the public list shows it now, if it does.
async fn listed(env: &Env, server_id: &str) -> Option<Value> {
    romevi_portal_api::features::listing::changed(&env.state).await;
    let mut anyone = Client::new(env, "10.0.31.9");
    let list = anyone.get("/api/v1/public/servers").await.body;
    list["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|server| server["id"] == server_id)
        .cloned()
}

async fn beat(game: &mut Client<'_>, instance: uuid::Uuid, extra: Value) -> Answer {
    let mut body = json!({ "instance_id": instance, "players": 1, "max_players": 8 });
    body.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    let response = game.post("/api/v1/game/heartbeat", body).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response
}

/// A server behind its owner's relay: its own address is never stored, it is listed at the relay
/// its heartbeats name once probed there, and a changed or missing relay unlists it.
pub async fn relayed_servers(env: &Env) {
    let mut owner = verified(env, "10.0.31.1", "relayer", "relayer@example.com").await;
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Behind a relay" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    let mut game = Client::new(env, HOME_IP);
    game.auth = Some(format!(
        "License {}",
        response.body["license_key"].as_str().unwrap()
    ));
    let instance = uuid::Uuid::new_v4();
    let session = json!({ "instance_id": instance, "port": 46060, "hostname": "Relayed", "version": "25", "max_players": 8, "key": "cd".repeat(32), "relayed": true });

    // The session: the request's address is not stored, nothing is probed, the reply says so.
    let response = game.post("/api/v1/game/session", session).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["relayed"], true);
    let waiting = Some("waiting for the relay".to_owned());
    assert_eq!(
        lease_row(env, &server_id).await,
        ("0.0.0.0".into(), 46060, true, waiting.clone(), false)
    );
    let mine = owner
        .get(&format!("/api/v1/servers/{server_id}"))
        .await
        .body;
    assert_eq!(
        (
            mine["relayed"].as_bool(),
            mine["address"].as_str(),
            mine["probe_error"].as_str()
        ),
        (Some(true), None, Some("waiting for the relay"))
    );
    assert!(listed(env, &server_id).await.is_none());

    // A relay that is not a public address is never placed (nor probed).
    let answer = beat(&mut game, instance, json!({ "relay": "10.0.0.5:46060" })).await;
    assert_eq!(answer.body["relayed"], true);
    assert_eq!(
        lease_row(env, &server_id).await,
        ("0.0.0.0".into(), 46060, true, waiting.clone(), false)
    );

    // A public relay: placed there, unlisted until the probe reached the server's key there.
    // A port outside is ignored on a relayed lease.
    probed_just_now(env, &server_id).await;
    beat(
        &mut game,
        instance,
        json!({ "relay": RELAY, "outside_port": 61000 }),
    )
    .await;
    assert_eq!(
        lease_row(env, &server_id).await,
        ("93.184.216.80".into(), 46060, true, None, false)
    );
    assert!(listed(env, &server_id).await.is_none(), "not probed yet");
    reached(env, &server_id, 0).await;
    let entry = listed(env, &server_id).await.expect("probed and listed");
    assert_eq!(
        (
            entry["address"].as_str(),
            entry["port"].as_i64(),
            entry["relayed"].as_bool(),
            entry["punch"].as_bool()
        ),
        (Some("93.184.216.80"), Some(46060), Some(true), Some(false))
    );
    let mine = owner
        .get(&format!("/api/v1/servers/{server_id}"))
        .await
        .body;
    assert_eq!(
        (mine["relayed"].as_bool(), mine["address"].as_str()),
        (Some(true), Some("93.184.216.80"))
    );

    // The same relay again changes nothing.
    beat(&mut game, instance, json!({ "relay": RELAY })).await;
    assert!(listed(env, &server_id).await.is_some());

    // Another relay: unlisted until probed there.
    beat(&mut game, instance, json!({ "relay": OTHER_RELAY })).await;
    assert_eq!(
        lease_row(env, &server_id).await,
        ("93.184.216.81".into(), 46061, true, None, false)
    );
    assert!(listed(env, &server_id).await.is_none());

    // No relay up: waiting again, unlisted.
    beat(&mut game, instance, json!({})).await;
    assert_eq!(
        lease_row(env, &server_id).await,
        ("0.0.0.0".into(), 46061, true, waiting, false)
    );
    assert!(listed(env, &server_id).await.is_none());
    // The home address was never stored anywhere on the lease.
    let stored: i64 =
        sqlx::query_scalar("SELECT count(*) FROM server_leases WHERE address = $1::inet")
            .bind(HOME_IP)
            .fetch_one(&env.state.db)
            .await
            .unwrap();
    assert_eq!(stored, 0);
    let released = game
        .post("/api/v1/game/release", json!({ "instance_id": instance }))
        .await;
    assert_eq!(released.status, StatusCode::NO_CONTENT);

    // `relay` on a lease that is not relayed changes nothing.
    let (mut direct, direct_instance, direct_id) = running_server(env, &mut owner).await;
    let answer = beat(&mut direct, direct_instance, json!({ "relay": RELAY })).await;
    assert_eq!(answer.body["relayed"], false);
    let (address, port, relayed, _, is_reached) = lease_row(env, &direct_id).await;
    assert_eq!(
        (address.as_str(), port, relayed, is_reached),
        ("203.0.113.20", 46060, false, true)
    );
    let entry = listed(env, &direct_id).await.expect("still listed");
    assert_eq!(entry["relayed"], false);

    // One that reports to another list: gone from the public list, its page and its lease as ever.
    let elsewhere = |unlisted: Option<bool>| {
        let mut session = json!({ "instance_id": direct_instance, "port": 46060, "hostname": "Elsewhere", "version": "25", "max_players": 8, "key": "cd".repeat(32) });
        if let Some(unlisted) = unlisted {
            session["unlisted"] = unlisted.into();
        }
        session
    };
    for (unlisted, shown) in [(Some(true), false), (Some(false), true), (None, true)] {
        let answer = direct
            .post("/api/v1/game/session", elsewhere(unlisted))
            .await;
        assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
        reached(env, &direct_id, 0).await;
        assert_eq!(listed(env, &direct_id).await.is_some(), shown);
        let page = owner
            .get(&format!("/api/v1/public/servers/{direct_id}/page"))
            .await;
        assert_eq!(page.body["online"], true, "{}", page.body);
    }
}
