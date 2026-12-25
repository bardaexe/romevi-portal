// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The claims of a join ticket (not checked here: the launcher tests check the signature).
pub fn ticket_claims(ticket: &str) -> Value {
    let payload = ticket.split('.').nth(1).unwrap();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Protocol 17 servers report their key with the session; the portal keeps it on the lease,
/// shows it with the list, the page and the owner's view, and hands it out with join tickets.
pub async fn server_keys(env: &Env) {
    let mut owner = verified(env, "10.0.13.1", "keyowner", "keyowner@example.com").await;
    let response = owner
        .post("/api/v1/servers", json!({ "name": "Keyed" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    let mut game = Client::new(env, "203.0.113.30");
    game.auth = Some(format!(
        "License {}",
        response.body["license_key"].as_str().unwrap()
    ));
    let instance = uuid::Uuid::new_v4();
    let session = |version: &str, key: Option<&str>| {
        let mut body = json!({ "instance_id": instance, "port": 46060, "hostname": "Keyed", "version": version, "max_players": 8 });
        if let Some(key) = key {
            body["key"] = json!(key);
        }
        body
    };
    let path = format!("/api/v1/servers/{server_id}");

    // Protocol 17 needs a key; any key must be 64 hex digits.
    for bad in [
        session("17", None),
        session("17", Some("nope")),
        session("17", Some(&"g".repeat(64))),
        session("17", Some(&"ab".repeat(33))),
        session("16", Some(&"ab".repeat(31))),
    ] {
        let response = game.post("/api/v1/game/session", bad.clone()).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::BAD_REQUEST, "invalid_key"),
            "{bad}"
        );
    }
    assert_eq!(
        owner.get(&path).await.body["online"],
        false,
        "no lease taken"
    );
    // A server before protocol 17 sends none: refused.
    let response = game.post("/api/v1/game/session", session("16", None)).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "invalid_key")
    );

    // Stored as reported (either case), shown lower-case to the owner.
    let key = "ab".repeat(32);
    let response = game
        .post(
            "/api/v1/game/session",
            session("17", Some(&key.to_uppercase())),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let mine = probed(&mut owner, &server_id).await;
    assert_eq!(
        (mine["key"].as_str(), mine["probe_error"].as_str()),
        (Some(key.as_str()), Some("private address"))
    );

    // Listed: the list, the server and its page carry the key.
    reached(env, &server_id, 0).await;
    let mut anyone = Client::new(env, "10.0.13.9");
    let list = anyone.get("/api/v1/public/servers").await;
    assert_eq!(list.body["total"], 1);
    assert_eq!(list.body["servers"][0]["key"], key.as_str());
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}"))
            .await
            .body["key"],
        key.as_str()
    );
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .body["key"],
        key.as_str()
    );

    // The join answer and the ticket carry the key of the server named; without one, neither.
    let (_browser, mut launcher, _) = launcher_player(env, "keyplayer", "10.0.13.2").await;
    let join = |server: Option<&str>| {
        let mut body = json!({ "audience": "cd".repeat(32) });
        if let Some(server) = server {
            body["server"] = json!(server);
        }
        body
    };
    let response = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["key"], key.as_str());
    let claims = ticket_claims(response.body["ticket"].as_str().unwrap());
    assert_eq!(
        (claims["key"].as_str(), claims["aud"].as_str()),
        (Some(key.as_str()), Some("cd".repeat(32).as_str()))
    );
    let response = launcher.post("/api/v1/launcher/join", join(None)).await;
    assert_eq!(response.body["key"], Value::Null);
    assert!(
        ticket_claims(response.body["ticket"].as_str().unwrap())
            .get("key")
            .is_none()
    );

    // The key the launcher's connection met goes into the ticket when the portal has none to name;
    // the answer does not vouch for it. The portal's own key comes first.
    let met = "9a".repeat(32);
    let join_met = |server: Option<&str>, key: &str| {
        let mut body = join(server);
        body["connection_key"] = json!(key);
        body
    };
    let response = launcher
        .post("/api/v1/launcher/join", join_met(None, &met.to_uppercase()))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["key"], Value::Null);
    let claims = ticket_claims(response.body["ticket"].as_str().unwrap());
    assert_eq!(claims["key"], met.as_str());
    let response = launcher
        .post("/api/v1/launcher/join", join_met(Some(&server_id), &met))
        .await;
    assert_eq!(response.body["key"], key.as_str());
    let claims = ticket_claims(response.body["ticket"].as_str().unwrap());
    assert_eq!(claims["key"], key.as_str());
    let response = launcher
        .post("/api/v1/launcher/join", join_met(None, "nope"))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "connection_key")
    );

    // A new key (the owner lost the server's db folder) replaces the old one at once, and the
    // server is not listed until the portal reached it with the new key.
    let new_key = "ef".repeat(32);
    let response = game
        .post("/api/v1/game/session", session("17", Some(&new_key)))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    romevi_portal_api::features::listing::changed(&env.state).await;
    let mine = owner.get(&path).await.body;
    assert_eq!(
        (
            mine["key"].as_str(),
            mine["reachable"].as_bool(),
            mine["reachable_at"].as_str()
        ),
        (Some(new_key.as_str()), Some(false), None)
    );
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    // Not listed, but running: the join answer still names its key.
    let response = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(response.body["key"], new_key.as_str());
    assert_eq!(
        ticket_claims(response.body["ticket"].as_str().unwrap())["key"],
        new_key.as_str()
    );
    // The same key again keeps what the last probe found.
    reached(env, &server_id, 0).await;
    let response = game
        .post("/api/v1/game/session", session("17", Some(&new_key)))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(owner.get(&path).await.body["reachable"], true);

    // Unlisted by its owner: nobody sees the key but the owner and joining launchers.
    let response = owner
        .call(Method::PATCH, &path, Some(json!({ "listed": false })))
        .await;
    assert_eq!(response.status, StatusCode::OK);
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let response = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(response.body["key"], new_key.as_str());

    // Stopped: no lease, no key.
    assert_eq!(
        game.post("/api/v1/game/release", json!({ "instance_id": instance }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let response = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(response.body["key"], Value::Null);
    assert!(
        ticket_claims(response.body["ticket"].as_str().unwrap())
            .get("key")
            .is_none()
    );
    assert_eq!(owner.get(&path).await.body["key"], Value::Null);
}
