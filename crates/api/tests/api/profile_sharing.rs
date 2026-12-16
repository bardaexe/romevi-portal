// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use crate::support::*;

/// The launcher gets a join ticket for the server: the player's play session there starts.
pub async fn join_server(launcher: &mut Client<'_>, server_id: &str) {
    let r = launcher
        .post(
            "/api/v1/launcher/join",
            json!({ "audience": "ab".repeat(32), "server": server_id }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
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
    let r = game
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": instance, "ids": [id] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body["requests"][0].clone()
}

pub async fn profile_sharing(env: &Env) {
    let mut owner = verified(env, "10.12.0.1", "share_owner", "share_owner@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let (mut browser, mut launcher, me) = launcher_player(env, "sharer", "10.12.0.2").await;
    let (_, mut stranger, _) = launcher_player(env, "stranger", "10.12.0.3").await;

    // Not on the server yet: nothing, whatever the server claims.
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // A heartbeat that lists the player proves nothing on its own: the launcher must have joined.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    join_server(&mut launcher, &server_id).await;
    // An unknown field is refused; so is another instance's call.
    let r = ask_profile(&mut game, instance, &me, &["nickname", "password"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_field")
    );
    let r = ask_profile(&mut game, uuid::Uuid::new_v4(), &me, &["nickname"]).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "lease_lost"));

    // Undecided: the player is asked, and nothing is shared meanwhile.
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["email", "nickname", "avatar", "email"],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["profile"], json!({}));
    assert_eq!(r.body["refused"], json!(["avatar", "nickname", "email"]));
    assert_eq!(
        r.body["request"]["fields"],
        json!(["avatar", "nickname", "email"])
    );
    assert_eq!(r.body["request"]["expires_in"], 120);
    let request = r.body["request"]["id"].as_str().unwrap().to_owned();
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
    assert_eq!(
        prompt.body["fields"],
        json!(["avatar", "nickname", "email"])
    );
    assert_eq!(prompt.body["email_verified"], true);
    // Someone else's launcher cannot read or answer it.
    let r = stranger
        .get(&format!("/api/v1/launcher/profile-requests/{request}"))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = stranger
        .post(
            &format!("/api/v1/launcher/profile-requests/{request}"),
            json!({ "share": ["nickname"] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // The player shares the nickname only; an answer counts once.
    let path = format!("/api/v1/launcher/profile-requests/{request}");
    let r = launcher.post(&path, json!({ "share": ["nickname"] })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let r = launcher.post(&path, json!({ "share": ["email"] })).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));
    let done = poll_profile(&mut game, instance, &request).await;
    assert_eq!(done["status"], "done");
    assert_eq!(done["profile"], json!({ "nickname": "sharer" }));
    assert_eq!(done["refused"], json!(["avatar", "email"]));
    // Another server's poll does not see it.
    let mut other_owner =
        verified(env, "10.12.0.4", "other_owner", "other_owner@example.com").await;
    let (mut other, other_instance, _) = running_server(env, &mut other_owner).await;
    let r = other
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": other_instance, "ids": [request] }),
        )
        .await;
    assert_eq!(r.body["requests"], json!([]));
    // ... nor ask about a player who is not on it.
    let r = ask_profile(&mut other, other_instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    // In the same session: the stored answers, without asking again.
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["nickname", "email", "avatar", "username"],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["profile"], json!({ "nickname": "sharer" }));
    // `username` was never asked: it is, once.
    assert_eq!(r.body["request"]["fields"], json!(["username"]));
    let path = format!(
        "/api/v1/launcher/profile-requests/{}",
        r.body["request"]["id"].as_str().unwrap()
    );
    // Closed without an answer: nothing is stored, the undecided field is refused, and it stays
    // askable in a later session.
    let r = launcher.post(&path, json!({ "dismiss": true })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let id = path.rsplit('/').next().unwrap().to_owned();
    let done = poll_profile(&mut game, instance, &id).await;
    assert_eq!(done["refused"], json!(["avatar", "username", "email"]));
    let r = ask_profile(&mut game, instance, &me, &["username"]).await;
    assert!(r.body["request"].is_null(), "{}", r.body);

    // A new session: refused fields may be asked once more. "Don't ask again" makes every
    // field not shared `never`; the nickname stays shared.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(&mut game, instance, &me, &["avatar", "email", "nickname"]).await;
    assert_eq!(
        r.body["request"]["fields"],
        json!(["avatar", "email"]),
        "{}",
        r.body
    );
    let id = r.body["request"]["id"].as_str().unwrap().to_owned();
    let r = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{id}"),
            json!({ "share": [], "never_ask": true }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body.as_array().unwrap().len(), 1, "{}", list.body);
    assert_eq!(list.body[0]["name"], "My label");
    assert_eq!(
        list.body[0]["fields"],
        json!({ "avatar": "never", "about": "never", "email": "never", "nickname": "shared", "username": "never" })
    );
    // Never asked again, in this session or the next.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["avatar", "email", "nickname", "about"],
    )
    .await;
    assert!(r.body["request"].is_null(), "{}", r.body);
    assert_eq!(r.body["profile"], json!({ "nickname": "sharer" }));

    // Revoking on the portal stops the answers; a server the player never decided for is not
    // there to change.
    let shares = format!("/api/v1/account/profile-shares/{server_id}");
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "nickname", "decision": "refused" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["fields"]["nickname"], "refused");
    let r = browser
        .call(
            Method::PUT,
            &format!("/api/v1/account/profile-shares/{}", uuid::Uuid::new_v4()),
            Some(json!({ "field": "nickname", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "nickname", "decision": "never" })),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_decision")
    );
    let r = game
        .post(
            "/api/v1/game/profiles",
            json!({ "instance_id": instance, "account": me, "fields": ["nickname"], "prompt": false }),
        )
        .await;
    assert_eq!(
        r.body,
        json!({ "profile": {}, "refused": ["nickname"], "request": null })
    );
    // Turned off, it may be asked once in this session.
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        r.body["request"]["fields"],
        json!(["nickname"]),
        "{}",
        r.body
    );

    // Undoing "Don't ask again": those fields are undecided, so askable.
    let r = browser
        .post(&format!("{shares}/ask-again"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.body[0]["fields"], json!({ "nickname": "refused" }));
    let r = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(r.body["request"]["fields"], json!(["about"]), "{}", r.body);
    let about = r.body["request"]["id"].as_str().unwrap().to_owned();

    // Unanswered in time: settled, the undecided field refused, and the answer comes too late.
    sqlx::query(
        "UPDATE profile_requests SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&about)
    .execute(&env.state.db)
    .await
    .unwrap();
    let done = poll_profile(&mut game, instance, &about).await;
    assert_eq!(
        (done["status"].as_str(), done["refused"].clone()),
        (Some("done"), json!(["about"]))
    );
    let r = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{about}"),
            json!({ "share": ["about"] }),
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));
    let r = launcher
        .get(&format!("/api/v1/launcher/profile-requests/{about}"))
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));

    // Email only while it is verified, and an avatar as the portal's address.
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "email", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(
        r.body["profile"],
        json!({ "email": "sharer@example.com" }),
        "{}",
        r.body
    );
    sqlx::query("UPDATE users SET email_verified_at = NULL WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(r.body["profile"], json!({}), "{}", r.body);
    assert_eq!(r.body["refused"], json!(["email"]));
    // Unverified, it is not even put to the player.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(&mut game, instance, &me, &["email"]).await;
    assert!(r.body["request"].is_null(), "{}", r.body);
    sqlx::query("UPDATE users SET email_verified_at = now() WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = upload_avatar(&mut browser, &jpeg(256, 256)).await;
    assert!(r.status.is_success(), "{}", r.body);
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "avatar", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = game
        .post(
            "/api/v1/game/profiles",
            json!({ "instance_id": instance, "account": me, "fields": ["avatar"], "prompt": false }),
        )
        .await;
    let avatar = r.body["profile"]["avatar"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        avatar.starts_with("http") && avatar.contains(&format!("/api/v1/public/avatars/{me}/")),
        "{}",
        r.body
    );

    // Gone from the server: its heartbeats no longer list the player, and the session is old.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 0, "max_players": 8, "accounts": [] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    sqlx::query("UPDATE play_sessions SET started_at = now() - interval '10 minutes' WHERE user_id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // Listed by its heartbeat again: on it.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // Joining another server ends being on this one.
    join_server(
        &mut launcher,
        &other_server_id(env, &other_owner_id(env, "other_owner").await).await,
    )
    .await;
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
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
