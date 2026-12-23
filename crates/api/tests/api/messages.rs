// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn profiles_and_messages(env: &Env, calls: &StreamCalls) {
    let mut ana = verified(env, "10.0.12.1", "ana", "ana@example.com").await;
    let mut ben = verified(env, "10.0.12.2", "ben", "ben@example.com").await;
    let mut cat = verified(env, "10.0.12.3", "cat", "cat@example.com").await;
    let mut dan = verified(env, "10.0.12.4", "dan", "dan@example.com").await;
    let (ana_id, ben_id, cat_id, dan_id) = (
        id_of(&mut ana).await,
        id_of(&mut ben).await,
        id_of(&mut cat).await,
        id_of(&mut dan).await,
    );
    befriend(&mut ana, &mut ben, "ben").await;
    befriend(&mut ana, &mut cat, "cat").await;

    // A profile, and who sees what on it.
    let response = ben
        .call(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(json!({ "about": "Racing on weekends." })),
        )
        .await;
    assert_eq!(
        response.body["about"], "Racing on weekends.",
        "{}",
        response.body
    );
    assert_eq!(
        response.body["nickname"], "ben",
        "the nickname stays when left out"
    );
    let privacy = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" });
    let response = ben
        .call(Method::PUT, "/api/v1/account/privacy", Some(privacy))
        .await;
    assert_eq!(
        response.body["privacy"]["show_about"], "friends",
        "{}",
        response.body
    );
    assert_eq!(
        ben.call(
            Method::PUT,
            "/api/v1/account/privacy",
            Some(json!({ "show_about": "all", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" }))
        )
        .await
        .code(),
        "invalid_privacy"
    );
    // Hosted assets are for developers for now: a friend without the role sees no list.
    let friend = cat.get("/api/v1/users/ben").await;
    assert_eq!(friend.body["assets"], Value::Null, "{}", friend.body);
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'ana'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let seen = ana.get("/api/v1/users/ben").await;
    assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
    assert_eq!(seen.body["about"], "Racing on weekends.");
    assert_eq!(seen.body["servers"], Value::Null, "servers: nobody");
    assert_eq!(seen.body["assets"], json!([]), "assets: friends");
    assert_eq!(seen.body["relation"]["friend"], "friends");
    assert_eq!(seen.body["relation"]["can_message"], true);
    let stranger = dan.get(&format!("/api/v1/users/{ben_id}")).await;
    assert_eq!(stranger.body["username"], "ben", "by id too");
    assert_eq!(stranger.body["about"], Value::Null);
    assert_eq!(stranger.body["assets"], Value::Null);
    assert_eq!(stranger.body["relation"]["can_request"], true);
    assert_eq!(stranger.body["relation"]["can_message"], false);
    let own = ben.get("/api/v1/users/@ben").await;
    assert_eq!(own.body["relation"]["me"], true);
    assert_eq!(own.body["servers"], json!([]), "you see your own");
    let anonymous = Client::new(env, "10.0.12.9").get("/api/v1/users/ben").await;
    assert_eq!(anonymous.body["relation"], Value::Null);
    assert_eq!(
        ana.get("/api/v1/users/nobody").await.status,
        StatusCode::NOT_FOUND
    );

    // Someone who takes no friend requests.
    let closed = json!({ "show_about": "everyone", "show_servers": "everyone", "show_assets": "friends", "friend_requests": "nobody", "messages": "friends" });
    dan.call(Method::PUT, "/api/v1/account/privacy", Some(closed))
        .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "dan" }))
            .await
            .code(),
        "not_accepting"
    );
    assert_eq!(
        ana.get("/api/v1/users/dan").await.body["relation"]["can_request"],
        false
    );

    // A block hides everything from the one blocked.
    ben.call(
        Method::PUT,
        &format!("/api/v1/friends/{dan_id}/block"),
        None,
    )
    .await;
    let blocked = dan.get("/api/v1/users/ben").await;
    assert_eq!(blocked.status, StatusCode::OK);
    assert_eq!(
        (
            &blocked.body["servers"],
            &blocked.body["relation"]["can_request"]
        ),
        (&Value::Null, &json!(false))
    );
    ben.call(
        Method::DELETE,
        &format!("/api/v1/friends/{dan_id}/block"),
        None,
    )
    .await;

    // The browser's token for Stream: its own user, and it is in Stream from then on.
    let token = ana.get("/api/v1/chat/token").await;
    assert_eq!(token.status, StatusCode::OK, "{}", token.body);
    assert_eq!(
        (
            &token.body["api_key"],
            &token.body["user_id"],
            &token.body["channel_type"]
        ),
        (&json!("test-key"), &json!(ana_id), &json!("romevi"))
    );
    assert_eq!(token.body["token"].as_str().unwrap().split('.').count(), 3);
    let upserts = stream_calls(calls, "POST", "/api/v2/users");
    assert_eq!(
        upserts.last().unwrap()["users"][&ana_id]["role"],
        "user",
        "{upserts:?}"
    );
    assert_eq!(
        Client::new(env, "10.0.12.9")
            .get("/api/v1/chat/token")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // Direct messages: friends only, one conversation per pair.
    let direct_response = ana
        .post("/api/v1/chat/direct", json!({ "user": ben_id }))
        .await;
    assert_eq!(
        direct_response.status,
        StatusCode::OK,
        "{}",
        direct_response.body
    );
    let direct = direct_response.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        ben.post("/api/v1/chat/direct", json!({ "user": ana_id }))
            .await
            .body["id"],
        json!(direct)
    );
    let made = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/query"),
    );
    assert_eq!(made.len(), 1, "made once");
    assert_eq!(made[0]["data"]["created_by_id"], json!(ana_id));
    assert_eq!(made[0]["data"]["members"].as_array().unwrap().len(), 2);
    let response = ana
        .post("/api/v1/chat/direct", json!({ "user": dan_id }))
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::FORBIDDEN, "not_friends")
    );

    let send = format!("/api/v1/chat/conversations/{direct}/messages");
    let response = ana.post(&send, json!({ "text": "  hi ben  " })).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let sent = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/message"),
    );
    assert_eq!(
        sent[0]["message"],
        json!({ "text": "hi ben", "user_id": ana_id })
    );
    assert_eq!(
        ana.post(&send, json!({ "text": " " })).await.code(),
        "invalid_message"
    );
    assert_eq!(
        ana.post(&send, json!({ "text": "x".repeat(2001) }))
            .await
            .code(),
        "invalid_message"
    );
    assert_eq!(
        dan.post(&send, json!({ "text": "let me in" })).await.status,
        StatusCode::NOT_FOUND,
        "only members"
    );
    assert_eq!(
        dan.get(&format!("/api/v1/chat/conversations/{direct}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ben.post(
            &format!("/api/v1/chat/conversations/{direct}/read"),
            json!({})
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );

    // Someone who takes no messages, then a block: the conversation stays readable, not writable.
    let quiet = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "nobody" });
    ben.call(Method::PUT, "/api/v1/account/privacy", Some(quiet))
        .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "cannot_message"
    );
    let open = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" });
    ben.call(Method::PUT, "/api/v1/account/privacy", Some(open))
        .await;
    ben.call(
        Method::PUT,
        &format!("/api/v1/friends/{ana_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "cannot_message"
    );
    let view = ana
        .get(&format!("/api/v1/chat/conversations/{direct}"))
        .await;
    assert_eq!(
        (&view.body["can_send"], &view.body["reason"]),
        (&json!(false), &json!("cannot_message"))
    );
    ben.call(
        Method::DELETE,
        &format!("/api/v1/friends/{ana_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "not_friends",
        "a block ended the friendship"
    );

    // Groups: the owner adds friends who take messages.
    let response = ana
        .post(
            "/api/v1/chat/groups",
            json!({ "name": "Crew", "members": [cat_id, dan_id] }),
        )
        .await;
    assert_eq!(response.code(), "cannot_add", "{}", response.body);
    let response = ana
        .post(
            "/api/v1/chat/groups",
            json!({ "name": "Crew", "members": [cat_id] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let group = response.body["id"].as_str().unwrap().to_owned();
    let made = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{group}/query"),
    );
    assert_eq!(made[0]["data"]["custom"]["name"], "Crew");
    let response = cat
        .post(
            &format!("/api/v1/chat/conversations/{group}/messages"),
            json!({ "text": "yo" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    assert_eq!(
        cat.call(
            Method::PATCH,
            &format!("/api/v1/chat/groups/{group}"),
            Some(json!({ "name": "Mine" }))
        )
        .await
        .code(),
        "not_owner"
    );
    let response = ana
        .call(
            Method::PATCH,
            &format!("/api/v1/chat/groups/{group}"),
            Some(json!({ "name": "The crew" })),
        )
        .await;
    assert_eq!(response.body["name"], "The crew", "{}", response.body);
    assert_eq!(
        ana.post(
            &format!("/api/v1/chat/groups/{group}/members"),
            json!({ "members": [ben_id] })
        )
        .await
        .code(),
        "cannot_add",
        "no longer friends"
    );
    assert_eq!(
        cat.call(
            Method::DELETE,
            &format!("/api/v1/chat/groups/{group}/members/{ana_id}"),
            None
        )
        .await
        .code(),
        "not_owner"
    );
    // The owner leaves: the group passes to cat; then cat leaves and it is gone.
    assert_eq!(
        ana.call(
            Method::DELETE,
            &format!("/api/v1/chat/groups/{group}/members/{ana_id}"),
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    let view = cat
        .get(&format!("/api/v1/chat/conversations/{group}"))
        .await;
    assert_eq!(view.body["owner_id"], json!(cat_id), "{}", view.body);
    assert_eq!(view.body["members"].as_array().unwrap().len(), 1);
    assert_eq!(
        ana.get(&format!("/api/v1/chat/conversations/{group}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    cat.call(
        Method::DELETE,
        &format!("/api/v1/chat/groups/{group}/members/{cat_id}"),
        None,
    )
    .await;
    assert_eq!(
        stream_calls(
            calls,
            "DELETE",
            &format!("/api/v2/chat/channels/romevi/{group}")
        )
        .len(),
        1
    );

    // A ticket's owner and the staff hear that it changed; nothing about what it says.
    let ticket_response = ana
        .post(
            "/api/v1/support/tickets",
            json!({ "subject": "Help please", "category": "account", "body": "Something broke." }),
        )
        .await;
    assert_eq!(
        ticket_response.status,
        StatusCode::CREATED,
        "{}",
        ticket_response.body
    );
    let ticket = ticket_response.body["id"].clone();
    let event = format!("/api/v2/chat/users/{ana_id}/event");
    let mut heard = Vec::new();
    for _ in 0..50 {
        heard = stream_calls(calls, "POST", &event);
        if !heard.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(
        heard[0]["event"],
        json!({ "type": "ticket_updated", "custom": { "ticket": ticket } })
    );

    // The launcher reaches the friends list with its token.
    let (access, _) = launcher_tokens(env, &mut ana, "10.0.12.5").await;
    let mut launcher = Client::new(env, "10.0.12.5");
    launcher.auth = Some(format!("Bearer {access}"));
    let friends = launcher.get("/api/v1/launcher/friends").await;
    assert_eq!(friends.status, StatusCode::OK, "{}", friends.body);
    assert_eq!(friends.body["friends"][0]["username"], "cat");
    let response = launcher
        .post(
            "/api/v1/launcher/friends/requests",
            json!({ "username": "ben" }),
        )
        .await;
    assert_eq!(response.body["status"], "requested", "{}", response.body);
    assert_eq!(
        Client::new(env, "10.0.12.6")
            .get("/api/v1/launcher/friends")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    launcher_conversations(env, calls, &mut launcher, &mut ana, &mut dan, &direct).await;
}

/// The launcher reads its conversations through the portal, which asks Stream as the player, and
/// writes and marks read with the browser's checks. `direct`: ana's conversation with ben, who
/// is no longer her friend.
async fn launcher_conversations(
    env: &Env,
    calls: &StreamCalls,
    launcher: &mut Client<'_>,
    ana: &mut Client<'_>,
    dan: &mut Client<'_>,
    direct: &str,
) {
    let ana_id = id_of(ana).await;
    let inbox = launcher.get("/api/v1/launcher/chat/conversations").await;
    assert_eq!(inbox.status, StatusCode::OK, "{}", inbox.body);
    assert_eq!(
        (&inbox.body["conversations"], &inbox.body["unread"]),
        (&json!([]), &json!(0)),
        "the fake Stream answers no channels"
    );
    let asked = stream_calls(calls, "POST", "/api/v2/chat/channels");
    let asked = asked.last().unwrap();
    assert_eq!(asked["user_id"], json!(ana_id));
    assert_eq!(
        asked["filter_conditions"],
        json!({ "type": "romevi", "members": { "$in": [ana_id] } })
    );

    let path = format!("/api/v1/launcher/chat/conversations/{direct}");
    let thread = launcher.get(&path).await;
    assert_eq!(thread.status, StatusCode::OK, "{}", thread.body);
    assert_eq!(
        (
            &thread.body["kind"],
            &thread.body["can_send"],
            &thread.body["messages"]
        ),
        (&json!("direct"), &json!(false), &json!([]))
    );
    let read = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/query"),
    );
    assert_eq!(read.last().unwrap()["user_id"], json!(ana_id));
    assert_eq!(read.last().unwrap()["messages"], json!({ "limit": 50 }));
    launcher.get(&format!("{path}?before=m7")).await;
    let earlier = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/query"),
    );
    assert_eq!(
        earlier.last().unwrap()["messages"],
        json!({ "limit": 50, "id_lt": "m7" }),
        "the messages before the oldest the launcher has"
    );
    assert_eq!(
        launcher
            .post(&format!("{path}/messages"), json!({ "text": "hi again" }))
            .await
            .code(),
        "not_friends",
        "the same checks as the browser"
    );
    assert_eq!(
        launcher
            .post(&format!("{path}/read"), json!({}))
            .await
            .status,
        StatusCode::NO_CONTENT
    );

    // A conversation with a friend: the launcher writes in it.
    let cat_id = ana.get("/api/v1/friends").await.body["friends"][0]["id"].clone();
    let with_cat = ana
        .post("/api/v1/chat/direct", json!({ "user": cat_id }))
        .await;
    let with_cat = with_cat.body["id"].as_str().unwrap().to_owned();
    let response = launcher
        .post(
            &format!("/api/v1/launcher/chat/conversations/{with_cat}/messages"),
            json!({ "text": "from the launcher" }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let sent = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{with_cat}/message"),
    );
    assert_eq!(sent[0]["message"]["text"], "from the launcher");

    // Someone in no conversation: Stream is not asked. Strangers' conversations do not exist.
    let (dan_access, _) = launcher_tokens(env, dan, "10.0.12.7").await;
    let mut dan_launcher = Client::new(env, "10.0.12.7");
    dan_launcher.auth = Some(format!("Bearer {dan_access}"));
    let before = stream_calls(calls, "POST", "/api/v2/chat/channels").len();
    let inbox = dan_launcher
        .get("/api/v1/launcher/chat/conversations")
        .await;
    assert_eq!(inbox.body["conversations"], json!([]), "{}", inbox.body);
    assert_eq!(
        stream_calls(calls, "POST", "/api/v2/chat/channels").len(),
        before
    );
    assert_eq!(dan_launcher.get(&path).await.status, StatusCode::NOT_FOUND);

    launcher_refuses_browsers(ana).await;
    launcher_groups(launcher, ana, dan, &with_cat).await;
    launcher_tickets(env, launcher, ana, &mut dan_launcher).await;
    launcher_people(launcher, ana).await;
}

/// The routes the launcher has as the browser does take its token only: a browser session gets
/// 401, whatever it asks for.
async fn launcher_refuses_browsers(browser: &mut Client<'_>) {
    let id = uuid::Uuid::new_v4();
    let routes = [
        (Method::GET, "chat/token".to_owned()),
        (Method::POST, "chat/direct".to_owned()),
        (Method::POST, "chat/groups".to_owned()),
        (Method::PATCH, format!("chat/groups/{id}")),
        (Method::DELETE, format!("chat/groups/{id}")),
        (Method::POST, format!("chat/groups/{id}/members")),
        (Method::DELETE, format!("chat/groups/{id}/members/{id}")),
        (Method::POST, "support/tickets".to_owned()),
        (Method::POST, format!("support/tickets/{id}/messages")),
        (Method::POST, format!("support/tickets/{id}/close")),
        (Method::GET, format!("users/{id}")),
        (Method::POST, "player-reports".to_owned()),
    ];
    for (method, path) in routes {
        let body = (method != Method::GET).then(|| json!({}));
        let response = browser
            .call(method.clone(), &format!("/api/v1/launcher/{path}"), body)
            .await;
        assert_eq!(
            response.status,
            StatusCode::UNAUTHORIZED,
            "{method} {path}: {}",
            response.body
        );
    }
}

/// Stream's token, a direct conversation and a group, from the launcher: what the browser gets.
async fn launcher_groups(
    launcher: &mut Client<'_>,
    ana: &mut Client<'_>,
    dan: &mut Client<'_>,
    with_cat: &str,
) {
    let ana_id = id_of(ana).await;
    let dan_id = id_of(dan).await;
    let cat_id = ana.get("/api/v1/friends").await.body["friends"][0]["id"].clone();
    let mut token = launcher.get("/api/v1/launcher/chat/token").await;
    let mut browsers = ana.get("/api/v1/chat/token").await;
    assert_eq!(token.status, StatusCode::OK, "{}", token.body);
    assert_eq!(token.body["user_id"], json!(ana_id));
    // The token itself is made anew each time.
    for answer in [&mut token, &mut browsers] {
        let fields = answer.body.as_object_mut().unwrap();
        assert!(fields.remove("token").is_some() && fields.remove("expires").is_some());
    }
    assert_eq!(token.body, browsers.body);

    let direct = "/api/v1/launcher/chat/direct";
    let response = launcher.post(direct, json!({ "user": cat_id })).await;
    assert_eq!(response.body, json!({ "id": with_cat }), "the same one");
    let response = launcher.post(direct, json!({ "user": dan_id })).await;
    assert_eq!(response.code(), "not_friends");

    let response = launcher
        .post(
            "/api/v1/launcher/chat/groups",
            json!({ "name": "Night shift", "members": [cat_id] }),
        )
        .await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let id = response.body["id"].as_str().unwrap().to_owned();
    let group = format!("/api/v1/launcher/chat/groups/{id}");
    let renamed = launcher
        .call(Method::PATCH, &group, Some(json!({ "name": "Day shift" })))
        .await;
    assert_eq!(renamed.body["name"], "Day shift", "{}", renamed.body);
    let seen = ana.get(&format!("/api/v1/chat/conversations/{id}")).await;
    assert_eq!(renamed.body, seen.body, "the browser's answer");
    let add = format!("{group}/members");
    let response = launcher.post(&add, json!({ "members": [dan_id] })).await;
    assert_eq!(response.code(), "cannot_add");
    let cat = cat_id.as_str().unwrap();
    let removed = launcher
        .call(Method::DELETE, &format!("{group}/members/{cat}"), None)
        .await;
    assert_eq!(removed.status, StatusCode::NO_CONTENT);
    let response = launcher.post(&add, json!({ "members": [cat_id] })).await;
    let members = response.body["members"].as_array().map(Vec::len);
    assert_eq!(members, Some(2), "{}", response.body);
    let deleted = launcher.call(Method::DELETE, &group, None).await;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert_eq!(
        ana.get(&format!("/api/v1/chat/conversations/{id}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

/// A ticket opened, answered and closed from the launcher. Staff roles do not count there.
async fn launcher_tickets(
    env: &Env,
    launcher: &mut Client<'_>,
    ana: &mut Client<'_>,
    dan_launcher: &mut Client<'_>,
) {
    let tickets = "/api/v1/launcher/support/tickets";
    let opened = launcher
        .post(
            tickets,
            json!({ "subject": "From the launcher", "category": "bug", "body": "It stops." }),
        )
        .await;
    assert_eq!(opened.status, StatusCode::CREATED, "{}", opened.body);
    let id = opened.body["id"].as_str().unwrap().to_owned();
    let browsers = format!("/api/v1/support/tickets/{id}");
    assert_eq!(opened.body, ana.get(&browsers).await.body);
    let replied = launcher
        .post(
            &format!("{tickets}/{id}/messages"),
            json!({ "body": "Still." }),
        )
        .await;
    assert_eq!(
        (
            &replied.body["status"],
            &replied.body["messages"][1]["body"]
        ),
        (&json!("open"), &json!("Still.")),
        "{}",
        replied.body
    );
    assert_eq!(replied.body, ana.get(&browsers).await.body);

    // Dan is staff: on the portal the ticket is his to answer, in his launcher it is not there.
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'dan'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let ticket = format!("{tickets}/{id}");
    assert_eq!(
        dan_launcher.get(&ticket).await.status,
        StatusCode::NOT_FOUND
    );
    for (path, body) in [("messages", json!({ "body": "Hi" })), ("close", json!({}))] {
        let response = dan_launcher.post(&format!("{ticket}/{path}"), body).await;
        assert_eq!(response.status, StatusCode::NOT_FOUND, "{path}");
    }

    let closed = launcher.post(&format!("{ticket}/close"), json!({})).await;
    assert_eq!(closed.body["status"], "closed", "{}", closed.body);
    let response = launcher
        .post(&format!("{ticket}/messages"), json!({ "body": "Wait" }))
        .await;
    assert_eq!(response.code(), "ticket_closed");
}

/// Someone's profile and a report about them, from the launcher.
async fn launcher_people(launcher: &mut Client<'_>, ana: &mut Client<'_>) {
    let profile = launcher.get("/api/v1/launcher/users/cat").await;
    assert_eq!(profile.status, StatusCode::OK, "{}", profile.body);
    assert_eq!(profile.body["relation"]["friend"], "friends");
    assert_eq!(profile.body, ana.get("/api/v1/users/cat").await.body);
    let report = json!({ "kind": "player", "target": profile.body["id"], "reason": "scam" });
    let sent = launcher
        .post("/api/v1/launcher/player-reports", report)
        .await;
    assert_eq!(sent.status, StatusCode::ACCEPTED, "{}", sent.body);
}

// ---- Telemetry ------------------------------------------------------------------------------
