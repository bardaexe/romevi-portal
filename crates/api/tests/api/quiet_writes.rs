// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Writes that would only repeat what is stored are skipped (in memory, `platform::recent`, or by
//! what the database keeps): the first one is made, the next inside the window is not, and what
//! they stand for holds.

use crate::support::*;

/// O1: a session's use is written once per five minutes, without a query in between.
pub async fn sessions_are_touched_once(env: &Env) {
    let db = &env.state.db;
    verified(
        env,
        "10.0.12.1",
        "quiet_session",
        "quiet_session@example.com",
    )
    .await;
    // A new session, made to look unused for ten minutes before its first request.
    let mut client = Client::new(env, "10.0.12.1");
    let response = client
        .post(
            "/api/v1/auth/login",
            json!({ "login": "quiet_session", "password": "a long enough password" }),
        )
        .await;
    assert!(response.status.is_success(), "{}", response.body);
    let newest = "(SELECT s.id FROM sessions s JOIN users u ON u.id = s.user_id \
                  WHERE u.username = 'quiet_session' ORDER BY s.id DESC LIMIT 1)";
    let back = format!(
        "UPDATE sessions SET last_seen_at = now() - interval '10 minutes' WHERE id = {newest}"
    );
    let fresh = format!(
        "SELECT last_seen_at > now() - interval '1 minute' FROM sessions WHERE id = {newest}"
    );
    sqlx::query(&back).execute(db).await.unwrap();
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::OK);
    let written: bool = sqlx::query_scalar(&fresh).fetch_one(db).await.unwrap();
    assert!(written, "the first request records the session's use");
    sqlx::query(&back).execute(db).await.unwrap();
    assert_eq!(client.get("/api/v1/auth/me").await.status, StatusCode::OK);
    let written: bool = sqlx::query_scalar(&fresh).fetch_one(db).await.unwrap();
    assert!(
        !written,
        "a second request inside five minutes writes nothing"
    );
}

/// O2: the friends lists in one statement, with the sign of life written once a minute.
pub async fn the_friends_list_reads_once(env: &Env) {
    let db = &env.state.db;
    let mut me = verified(env, "10.0.12.2", "quiet_friend", "quiet_friend@example.com").await;
    let mut asker = verified(env, "10.0.12.3", "quiet_asker", "quiet_asker@example.com").await;
    verified(env, "10.0.12.4", "quiet_asked", "quiet_asked@example.com").await;
    let mut blocked = verified(
        env,
        "10.0.12.5",
        "quiet_blocked",
        "quiet_blocked@example.com",
    )
    .await;
    asker
        .post(
            "/api/v1/friends/requests",
            json!({ "username": "quiet_friend" }),
        )
        .await;
    me.post(
        "/api/v1/friends/requests",
        json!({ "username": "quiet_asked" }),
    )
    .await;
    let blocked_id = id_of(&mut blocked).await;
    let response = me
        .call(
            Method::PUT,
            &format!("/api/v1/friends/{blocked_id}/block"),
            None,
        )
        .await;
    assert!(response.status.is_success(), "{}", response.body);

    let list = me.get("/api/v1/friends").await.body;
    let names = |key: &str| -> Vec<String> {
        list[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|person| person["username"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(names("friends"), Vec::<String>::new());
    assert_eq!(names("incoming"), ["quiet_asker"]);
    assert_eq!(names("outgoing"), ["quiet_asked"]);
    assert_eq!(names("blocked"), ["quiet_blocked"]);
    let person = &list["incoming"][0];
    let mut keys: Vec<&str> = person
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["avatar_url", "id", "nickname", "username"]);

    // The sign of life: written by a read once it is a minute old, not before.
    let seen_recently =
        "SELECT seen_at > now() - interval '1 minute' FROM users WHERE username = 'quiet_friend'";
    let set_back = |interval: &'static str| async move {
        sqlx::query(&format!(
            "UPDATE users SET seen_at = now() - interval '{interval}' WHERE username = 'quiet_friend'"
        ))
        .execute(db)
        .await
        .unwrap();
    };
    let renewed = || async {
        sqlx::query_scalar::<_, bool>(
            "SELECT seen_at > now() - interval '10 seconds' FROM users WHERE username = 'quiet_friend'",
        )
        .fetch_one(db)
        .await
        .unwrap()
    };
    assert!(
        sqlx::query_scalar::<_, bool>(seen_recently)
            .fetch_one(db)
            .await
            .unwrap(),
        "the first read writes it"
    );
    set_back("30 seconds").await;
    me.get("/api/v1/friends").await;
    assert!(!renewed().await, "a read inside the minute leaves it");
    set_back("10 minutes").await;
    me.get("/api/v1/friends").await;
    assert!(renewed().await, "a read after the minute renews it");
}

/// O3: a heartbeat renews the lease, the hour's peak and its players' `seen_at` in one
/// statement, and writes the player list only when it differs from what the lease last wrote
/// (or that is ten minutes old).
pub async fn heartbeats_write_presence_when_it_changes(env: &Env) {
    let db = &env.state.db;
    let mut owner = verified(env, "10.0.12.6", "quiet_host", "quiet_host@example.com").await;
    let mut one = verified(env, "10.0.12.7", "quiet_one", "quiet_one@example.com").await;
    let mut two = verified(env, "10.0.12.8", "quiet_two", "quiet_two@example.com").await;
    let (one_id, two_id) = (id_of(&mut one).await, id_of(&mut two).await);
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let beat = |instance: uuid::Uuid, players: i64, accounts: Vec<&str>| json!({ "instance_id": instance, "players": players, "max_players": 8, "accounts": accounts });
    let response = game
        .post("/api/v1/game/heartbeat", beat(instance, 5, vec![&one_id]))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let peak: i32 =
        sqlx::query_scalar("SELECT max(peak) FROM server_player_hours WHERE server_id = $1::uuid")
            .bind(&server_id)
            .fetch_one(db)
            .await
            .unwrap();
    assert_eq!(peak, 5, "the heartbeat records the hour's peak");

    let count = |sql: &'static str| async move {
        sqlx::query_scalar::<_, i64>(sql)
            .fetch_one(db)
            .await
            .unwrap()
    };
    let run = |sql: &'static str| async move {
        sqlx::query(sql).execute(db).await.unwrap();
    };
    let fresh =
        "SELECT count(*) FROM server_presence WHERE seen_at > now() - interval '30 seconds'";
    let lease_of = |server_id: String| async move {
        sqlx::query_as::<_, (Option<i64>, Option<time::OffsetDateTime>)>(
            "SELECT presence_hash, presence_written_at FROM server_leases WHERE server_id = $1::uuid",
        )
        .bind(server_id)
        .fetch_one(db)
        .await
        .unwrap()
    };
    assert_eq!(count(fresh).await, 1, "the first heartbeat writes the row");
    let (hash, written) = lease_of(server_id.clone()).await;
    assert!(hash.is_some() && written.is_some(), "and what it wrote");

    // The same players, their row 40 s old: nothing is written.
    run("UPDATE server_presence SET seen_at = now() - interval '40 seconds'").await;
    game.post("/api/v1/game/heartbeat", beat(instance, 5, vec![&one_id]))
        .await;
    assert_eq!(count(fresh).await, 0, "a row under 45 s old is left");
    assert_eq!(lease_of(server_id.clone()).await, (hash, written));
    // The row 60 s old: the heartbeat renews its seen_at, the list is not written again.
    run("UPDATE server_presence SET seen_at = now() - interval '60 seconds'").await;
    game.post("/api/v1/game/heartbeat", beat(instance, 5, vec![&one_id]))
        .await;
    assert_eq!(count(fresh).await, 1, "renewed by the heartbeat");
    assert_eq!(lease_of(server_id.clone()).await, (hash, written));
    // Written eleven minutes ago: written again, whatever happened to the rows.
    run("UPDATE server_leases SET presence_written_at = now() - interval '11 minutes'").await;
    game.post("/api/v1/game/heartbeat", beat(instance, 5, vec![&one_id]))
        .await;
    let (_, rewritten) = lease_of(server_id.clone()).await;
    assert!(rewritten > written, "rewritten after ten minutes");
    // A row gone and the hash forgotten: the next heartbeat writes the list again.
    run("DELETE FROM server_presence").await;
    run("UPDATE server_leases SET presence_hash = NULL").await;
    game.post("/api/v1/game/heartbeat", beat(instance, 5, vec![&one_id]))
        .await;
    assert_eq!(count("SELECT count(*) FROM server_presence").await, 1);

    // Another server reports the same player: it takes the row over, and the first server's
    // lease writes its list again at its next heartbeat.
    let mut other_owner =
        verified(env, "10.0.12.9", "quiet_host2", "quiet_host2@example.com").await;
    let (mut other_game, other_instance, _) = running_server(env, &mut other_owner).await;
    let response = other_game
        .post(
            "/api/v1/game/heartbeat",
            beat(other_instance, 1, vec![&one_id]),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(lease_of(server_id.clone()).await.0, None);

    // Someone joined: both rows on the first server.
    game.post(
        "/api/v1/game/heartbeat",
        beat(instance, 6, vec![&two_id, &one_id]),
    )
    .await;
    let on_first: i64 =
        sqlx::query_scalar("SELECT count(*) FROM server_presence WHERE server_id = $1::uuid")
            .bind(&server_id)
            .fetch_one(db)
            .await
            .unwrap();
    assert_eq!(on_first, 2);
    // Ended: nobody plays there any more.
    game.post("/api/v1/game/heartbeat", beat(instance, 0, vec![]))
        .await;
    assert_eq!(count("SELECT count(*) FROM server_presence").await, 0);
}

/// A lease renewed on this instance is known to be held for a minute without a query; a
/// released one is not.
pub async fn the_lease_is_known_after_a_heartbeat(env: &Env) {
    let db = &env.state.db;
    let mut owner = verified(env, "10.0.12.10", "quiet_lease", "quiet_lease@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let punches = |game: &Client<'_>| {
        game.request(Method::GET, "/api/v1/game/punches?wait=0")
            .header("x-romevi-instance", instance.to_string())
            .body(Body::empty())
            .unwrap()
    };
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 0, "max_players": 8 }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    sqlx::query("DELETE FROM server_leases WHERE server_id = $1::uuid")
        .bind(&server_id)
        .execute(db)
        .await
        .unwrap();
    let request = punches(&game);
    let response = game.send(request).await;
    assert_eq!(response.status, StatusCode::OK, "known: {}", response.body);

    // A fresh lease, released: asked of the database again, and lost.
    let response = game
        .post("/api/v1/game/session", json!({ "instance_id": instance, "port": 46060, "hostname": "Leonida Free Roam", "max_players": 8, "key": "abababababababababababababababababababababababababababababababab" }))
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let response = game
        .post("/api/v1/game/release", json!({ "instance_id": instance }))
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let request = punches(&game);
    assert_eq!(game.send(request).await.code(), "lease_lost");
}
