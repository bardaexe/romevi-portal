// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

pub async fn put_picture(
    owner: &mut Client<'_>,
    server_id: &str,
    kind: &str,
    file: Vec<u8>,
) -> Answer {
    let boundary = "romeviboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"page.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = owner
        .request(
            Method::POST,
            &format!("/api/v1/servers/{server_id}/pictures/{kind}"),
        )
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    owner.send(request).await
}

/// Waits for the probe a new session starts, and answers the owner's view of the server.
pub async fn probed(owner: &mut Client<'_>, server_id: &str) -> Value {
    for _ in 0..100 {
        let mine = owner
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .body;
        if !mine["probe_error"].is_null() || mine["reachable"] == true {
            return mine;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the server was never probed");
}

/// What a successful probe `seconds` ago stores. The portal never connects to the tests' game
/// servers (documentation addresses), so the tests stand in for the probe.
pub async fn reached(env: &Env, server_id: &str, seconds: i64) {
    sqlx::query(
        "UPDATE server_leases SET reachable_at = now() - make_interval(secs => $2), probe_error = NULL \
         WHERE server_id = $1::uuid",
    )
    .bind(server_id)
    .bind(seconds as f64)
    .execute(&env.state.db)
    .await
    .unwrap();
    romevi_portal_api::features::listing::changed(&env.state).await;
}

/// A server with a license, started by its game server; answers (game client, instance, server id).
pub async fn running_server<'a>(
    env: &'a Env,
    owner: &mut Client<'a>,
) -> (Client<'a>, uuid::Uuid, String) {
    let response = owner
        .post("/api/v1/servers", json!({ "name": "My label" }))
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let mut game = Client::new(env, "203.0.113.20");
    game.auth = Some(format!(
        "License {}",
        response.body["license_key"].as_str().unwrap()
    ));
    let instance = uuid::Uuid::new_v4();
    let session = game
        .post("/api/v1/game/session", json!({ "instance_id": instance, "port": 46060, "hostname": "Leonida Free Roam", "max_players": 8, "key": "abababababababababababababababababababababababababababababababab" }))
        .await;
    assert_eq!(session.status, StatusCode::OK, "{}", session.body);
    let server_id = response.body["server"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        probed(owner, &server_id).await["probe_error"],
        "private address"
    );
    reached(env, &server_id, 0).await;
    (game, instance, server_id)
}
