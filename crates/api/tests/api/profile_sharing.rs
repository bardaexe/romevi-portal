// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The launcher gets a join ticket for the server: the player's play session there starts.
pub async fn join_server(launcher: &mut Client<'_>, server_id: &str) {
    let response = launcher
        .post(
            "/api/v1/launcher/join",
            json!({ "audience": "ab".repeat(32), "server": server_id }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
}

pub async fn ask_profile(
    game: &mut Client<'_>,
    instance: uuid::Uuid,
    account: &str,
    fields: &[&str],
) -> Answer {
    game.post(
        "/api/v1/game/profiles",
        json!({ "instance_id": instance, "account": account, "fields": fields }),
    )
    .await
}

/// The stored decisions only, as for a launcher that cannot show a prompt.
pub async fn ask_stored(
    game: &mut Client<'_>,
    instance: uuid::Uuid,
    account: &str,
    fields: &[&str],
) -> Answer {
    game.post(
        "/api/v1/game/profiles",
        json!({ "instance_id": instance, "account": account, "fields": fields, "prompt": false }),
    )
    .await
}

pub async fn poll_profile(game: &mut Client<'_>, instance: uuid::Uuid, id: &str) -> Value {
    let response = game
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": instance, "ids": [id] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    response.body["requests"][0].clone()
}

pub async fn profile_sharing(env: &Env) {
    let mut owner = verified(env, "10.12.0.1", "share_owner", "share_owner@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let (mut browser, mut launcher, me) = launcher_player(env, "sharer", "10.12.0.2").await;
    let (_, mut stranger, _) = launcher_player(env, "stranger", "10.12.0.3").await;
    let about = json!({ "about": "I drive slowly." });
    let response = browser
        .call(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(about.clone()),
        )
        .await;
    assert!(response.status.is_success(), "{}", response.body);

    // Not on the server yet: nothing, whatever the server claims.
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // A heartbeat that lists the player proves nothing on its own: the launcher must have joined.
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    join_server(&mut launcher, &server_id).await;
    // An unknown field is refused; so is another instance's call.
    let response = ask_profile(&mut game, instance, &me, &["about", "password"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "invalid_field")
    );
    // Names and picture are no decision: `/game/players` answers them.
    let response = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "invalid_field")
    );
    let response = ask_profile(&mut game, uuid::Uuid::new_v4(), &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "lease_lost")
    );

    // Undecided: the player is asked, and nothing is shared meanwhile.
    let response = ask_profile(&mut game, instance, &me, &["about", "email", "about"]).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["profile"], json!({}));
    assert_eq!(response.body["refused"], json!(["email", "about"]));
    assert_eq!(
        response.body["request"]["fields"],
        json!(["email", "about"])
    );
    assert_eq!(response.body["request"]["expires_in"], 120);
    let request = response.body["request"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        poll_profile(&mut game, instance, &request).await["status"],
        "pending"
    );

    // The launcher reads it: the server's name as the portal lists it.
    let prompt = launcher
        .get(&format!("/api/v1/launcher/profile-requests/{request}"))
        .await;
    assert_eq!(prompt.status, StatusCode::OK, "{}", prompt.body);
    assert_eq!(prompt.body["server"]["name"], "My label");
    assert_eq!(prompt.body["server"]["id"], server_id.as_str());
    assert_eq!(prompt.body["fields"], json!(["email", "about"]));
    assert_eq!(prompt.body["email_verified"], true);
    // Someone else's launcher cannot read or answer it.
    let response = stranger
        .get(&format!("/api/v1/launcher/profile-requests/{request}"))
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let response = stranger
        .post(
            &format!("/api/v1/launcher/profile-requests/{request}"),
            json!({ "share": ["about"] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);

    // The player shares the about text only; an answer counts once.
    let path = format!("/api/v1/launcher/profile-requests/{request}");
    let response = launcher.post(&path, json!({ "share": ["about"] })).await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let response = launcher.post(&path, json!({ "share": ["email"] })).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "settled")
    );
    let done = poll_profile(&mut game, instance, &request).await;
    assert_eq!(done["status"], "done");
    assert_eq!(done["profile"], about);
    assert_eq!(done["refused"], json!(["email"]));
    // Another server's poll does not see it.
    let mut other_owner =
        verified(env, "10.12.0.4", "other_owner", "other_owner@example.com").await;
    let (mut other, other_instance, _) = running_server(env, &mut other_owner).await;
    let response = other
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": other_instance, "ids": [request] }),
        )
        .await;
    assert_eq!(response.body["requests"], json!([]));
    // ... nor ask about a player who is not on it.
    let response = ask_profile(&mut other, other_instance, &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    // In the same session: the stored answers, without asking again.
    let response = ask_profile(&mut game, instance, &me, &["about", "email"]).await;
    assert_eq!(
        response.body,
        json!({ "profile": about, "refused": ["email"], "request": null })
    );

    // A new session: a refused field may be asked once more. Closed without an answer, nothing is
    // stored, and it is not asked again in this session.
    join_server(&mut launcher, &server_id).await;
    let response = ask_profile(&mut game, instance, &me, &["email", "about"]).await;
    assert_eq!(
        response.body["request"]["fields"],
        json!(["email"]),
        "{}",
        response.body
    );
    let id = response.body["request"]["id"].as_str().unwrap().to_owned();
    let path = format!("/api/v1/launcher/profile-requests/{id}");
    let response = launcher.post(&path, json!({ "dismiss": true })).await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let done = poll_profile(&mut game, instance, &id).await;
    assert_eq!(done["refused"], json!(["email"]));
    let response = ask_profile(&mut game, instance, &me, &["email"]).await;
    assert!(response.body["request"].is_null(), "{}", response.body);

    // The next one: "Don't ask again" makes every field not shared `never`; the about text stays
    // shared.
    join_server(&mut launcher, &server_id).await;
    let response = ask_profile(&mut game, instance, &me, &["email", "about"]).await;
    let id = response.body["request"]["id"].as_str().unwrap().to_owned();
    let response = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{id}"),
            json!({ "share": [], "never_ask": true }),
        )
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body.as_array().unwrap().len(), 1, "{}", list.body);
    assert_eq!(list.body[0]["name"], "My label");
    assert_eq!(
        list.body[0]["fields"],
        json!({ "email": "never", "about": "shared" })
    );
    // Never asked again, in this session or the next.
    join_server(&mut launcher, &server_id).await;
    let response = ask_profile(&mut game, instance, &me, &["email", "about"]).await;
    assert!(response.body["request"].is_null(), "{}", response.body);
    assert_eq!(response.body["profile"], about);

    // Revoking on the portal stops the answers; a server the player never decided for is not
    // there to change.
    let shares = format!("/api/v1/account/profile-shares/{server_id}");
    let response = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "about", "decision": "refused" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["fields"]["about"], "refused");
    let response = browser
        .call(
            Method::PUT,
            &format!("/api/v1/account/profile-shares/{}", uuid::Uuid::new_v4()),
            Some(json!({ "field": "about", "decision": "shared" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let response = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "about", "decision": "never" })),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::BAD_REQUEST, "invalid_decision")
    );
    let response = game
        .post(
            "/api/v1/game/profiles",
            json!({ "instance_id": instance, "account": me, "fields": ["about"], "prompt": false }),
        )
        .await;
    assert_eq!(
        response.body,
        json!({ "profile": {}, "refused": ["about"], "request": null })
    );
    // Turned off, it may be asked once in this session.
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(
        response.body["request"]["fields"],
        json!(["about"]),
        "{}",
        response.body
    );

    // Undoing "Don't ask again": those fields are undecided, so askable.
    let response = browser
        .post(&format!("{shares}/ask-again"), json!({}))
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.body[0]["fields"], json!({ "about": "refused" }));
    let response = ask_profile(&mut game, instance, &me, &["email"]).await;
    assert_eq!(
        response.body["request"]["fields"],
        json!(["email"]),
        "{}",
        response.body
    );
    let open = response.body["request"]["id"].as_str().unwrap().to_owned();

    // Unanswered in time: settled, the undecided field refused, and the answer comes too late.
    sqlx::query(
        "UPDATE profile_requests SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&open)
    .execute(&env.state.db)
    .await
    .unwrap();
    let done = poll_profile(&mut game, instance, &open).await;
    assert_eq!(
        (done["status"].as_str(), done["refused"].clone()),
        (Some("done"), json!(["email"]))
    );
    let response = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{open}"),
            json!({ "share": ["email"] }),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "settled")
    );
    let response = launcher
        .get(&format!("/api/v1/launcher/profile-requests/{open}"))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "settled")
    );

    // Email only while it is verified.
    let response = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "email", "decision": "shared" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let response = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(
        response.body["profile"],
        json!({ "email": "sharer@example.com" }),
        "{}",
        response.body
    );
    sqlx::query("UPDATE users SET email_verified_at = NULL WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let response = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(response.body["profile"], json!({}), "{}", response.body);
    assert_eq!(response.body["refused"], json!(["email"]));
    // Unverified, it is not even put to the player.
    join_server(&mut launcher, &server_id).await;
    let response = ask_profile(&mut game, instance, &me, &["email"]).await;
    assert!(response.body["request"].is_null(), "{}", response.body);
    sqlx::query("UPDATE users SET email_verified_at = now() WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    // A shared about text the player emptied is an empty text.
    let response = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "about", "decision": "shared" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let response = browser
        .call(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(json!({ "about": "" })),
        )
        .await;
    assert!(response.status.is_success(), "{}", response.body);
    let response = ask_stored(&mut game, instance, &me, &["about"]).await;
    assert_eq!(response.body["profile"], json!({ "about": "" }));

    // Gone from the server: its heartbeats no longer list the player, and the session is old.
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 0, "max_players": 8, "accounts": [] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    sqlx::query("UPDATE play_sessions SET started_at = now() - interval '10 minutes' WHERE user_id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // Listed by its heartbeat again: on it.
    let response = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    // Joining another server ends being on this one.
    join_server(
        &mut launcher,
        &other_server_id(env, &other_owner_id(env, "other_owner").await).await,
    )
    .await;
    let response = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
}

/// What the launcher reads and sends before a join.
pub async fn launcher_shares(env: &Env) {
    let mut owner = verified(env, "10.14.0.1", "before_owner", "before_owner@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let (_, mut launcher, me) = launcher_player(env, "before", "10.14.0.2").await;
    let address = format!("/api/v1/launcher/profile-shares/{server_id}");

    let response = launcher.get("/api/v1/launcher/profile-shares").await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["servers"], json!([]));
    let verified = response.body["email_verified"].as_bool().unwrap();

    // No decision is needed before the first one, and it holds for the server's own question.
    for (field, decision) in [("about", "shared"), ("email", "refused")] {
        let body = json!({ "field": field, "decision": decision });
        let response = launcher.call(Method::PUT, &address, Some(body)).await;
        assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    }
    let response = launcher.get("/api/v1/launcher/profile-shares").await;
    assert_eq!(response.body["servers"][0]["server_id"], json!(server_id));
    assert_eq!(
        response.body["servers"][0]["fields"],
        json!({ "about": "shared", "email": "refused" })
    );
    join_server(&mut launcher, &server_id).await;
    let response = ask_stored(&mut game, instance, &me, &["about", "email"]).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert!(response.body["profile"].get("about").is_some());
    assert_eq!(response.body["refused"], json!(["email"]));

    // An address nobody confirmed is not promised to a server.
    let response = launcher
        .call(
            Method::PUT,
            &address,
            Some(json!({ "field": "email", "decision": "shared" })),
        )
        .await;
    let expected = if verified {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::BAD_REQUEST
    };
    assert_eq!(response.status, expected, "{}", response.body);

    for (body, code) in [
        (
            json!({ "field": "nickname", "decision": "shared" }),
            "invalid_field",
        ),
        (
            json!({ "field": "about", "decision": "never" }),
            "invalid_decision",
        ),
    ] {
        let response = launcher.call(Method::PUT, &address, Some(body)).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::BAD_REQUEST, code)
        );
    }
    let nowhere = format!("/api/v1/launcher/profile-shares/{}", uuid::Uuid::now_v7());
    let response = launcher
        .call(
            Method::PUT,
            &nowhere,
            Some(json!({ "field": "about", "decision": "shared" })),
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    let response = Client::new(env, "10.14.0.3")
        .get("/api/v1/launcher/profile-shares")
        .await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
}

/// Who the players are that joined: for the server they are on, and only that one.
pub async fn joined_players(env: &Env) {
    let mut owner = verified(env, "10.15.0.1", "names_owner", "names_owner@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let mut other_owner =
        verified(env, "10.15.0.2", "names_other", "names_other@example.com").await;
    let (mut other, other_instance, other_id) = running_server(env, &mut other_owner).await;
    let (mut browser, mut launcher, me) = launcher_player(env, "pictured", "10.15.0.3").await;
    let (_, mut plain, plain_id) = launcher_player(env, "plain", "10.15.0.4").await;
    let ask = |instance: uuid::Uuid, accounts: Value| json!({ "instance_id": instance, "accounts": accounts });
    let path = "/api/v1/game/players";

    // Nobody joined yet.
    let both = json!([me, plain_id]);
    let response = game.post(path, ask(instance, both.clone())).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body, json!({ "players": [] }));

    let uploaded = upload_avatar(&mut browser, &jpeg(256, 256)).await;
    assert!(uploaded.status.is_success(), "{}", uploaded.body);
    let picture = uploaded.body["avatar_url"].as_str().unwrap().to_owned();
    join_server(&mut launcher, &server_id).await;
    join_server(&mut plain, &other_id).await;
    // One is here, with a picture and nothing the player decides about; the other is elsewhere.
    let response = game.post(path, ask(instance, both.clone())).await;
    let told = response.body["players"][0]["picture"].as_str().unwrap();
    assert!(
        told.starts_with("http") && told.ends_with(&picture),
        "{told}"
    );
    assert_eq!(
        response.body,
        json!({ "players": [{ "account": me, "username": "pictured", "nickname": "pictured", "picture": told }] })
    );
    // Without a picture there is none in the answer.
    let response = other.post(path, ask(other_instance, both.clone())).await;
    assert_eq!(
        response.body,
        json!({ "players": [{ "account": plain_id, "username": "plain", "nickname": "plain" }] })
    );
    // Joining another server ends being on this one.
    join_server(&mut launcher, &other_id).await;
    let response = game.post(path, ask(instance, both.clone())).await;
    assert_eq!(response.body, json!({ "players": [] }));

    // A full server of 2048 starts in 32 requests of 64.
    let many = |count: usize| json!((0..count).map(|_| uuid::Uuid::now_v7()).collect::<Vec<_>>());
    for _ in 0..32 {
        let response = game.post(path, ask(instance, many(64))).await;
        assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    }
    for count in [0, 65] {
        let response = game.post(path, ask(instance, many(count))).await;
        assert_eq!(
            (response.status, response.code()),
            (StatusCode::BAD_REQUEST, "invalid_accounts")
        );
    }
    let response = game
        .post(path, ask(uuid::Uuid::new_v4(), both.clone()))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::CONFLICT, "lease_lost")
    );
    let mut nobody = Client::new(env, "10.15.0.5");
    let response = nobody.post(path, ask(instance, both)).await;
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    // A server without a license reads the public profile, by account id.
    let response = nobody.get(&format!("/api/v1/users/{me}")).await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    assert_eq!(response.body["username"], "pictured");
    assert_eq!(response.body["nickname"], "pictured");
    assert_eq!(response.body["avatar_url"], json!(picture));
}

pub async fn other_owner_id(env: &Env, username: &str) -> uuid::Uuid {
    sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
        .bind(username)
        .fetch_one(&env.state.db)
        .await
        .unwrap()
}

pub async fn other_server_id(env: &Env, owner: &uuid::Uuid) -> String {
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM servers WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(&env.state.db)
        .await
        .unwrap()
        .to_string()
}
