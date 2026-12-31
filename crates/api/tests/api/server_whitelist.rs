// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The whitelist: who may change it, what the server takes of it, and that every change makes
/// another revision.
pub async fn server_whitelist(env: &Env) {
    let mut owner = verified(env, "10.0.37.1", "wl_owner", "wl_owner@example.com").await;
    let mut helper = verified(env, "10.0.37.2", "wl_helper", "wl_helper@example.com").await;
    let mut player = verified(env, "10.0.37.3", "wl_player", "wl_player@example.com").await;
    let (mut game, instance, server) = running_server(env, &mut owner).await;
    let list = format!("/api/v1/servers/{server}/whitelist");
    let players = format!("{list}/players");
    let beat = json!({ "instance_id": instance, "players": 0, "max_players": 8 });

    // Never touched: nothing is told, and an unlocked session leaves it so.
    let told = game.post("/api/v1/game/heartbeat", beat.clone()).await;
    assert_eq!(told.body["whitelist"], Value::Null, "{}", told.body);

    // Rights: a stranger finds nothing, a helper without the right may not, one with it may.
    assert_eq!(player.get(&list).await.status, StatusCode::NOT_FOUND);
    confirmed(&mut owner).await;
    let people = format!("/api/v1/servers/{server}/panel/people");
    let may = |rights: Value| json!({ "username": "wl_helper", "rights": rights });
    owner.post(&people, may(json!(["players"]))).await;
    assert_eq!(helper.get(&list).await.code(), "right_missing");
    assert_eq!(
        helper
            .call(Method::PUT, &list, Some(json!({ "enabled": true })))
            .await
            .code(),
        "right_missing"
    );
    let added = owner.post(&people, may(json!(["whitelist"]))).await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    let on = json!({ "enabled": true, "message": "Apply on our forum" });
    let set = helper.call(Method::PUT, &list, Some(on)).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.body);

    // A list, with one nobody is called. The note stays here.
    let body = json!({ "names": ["WL_player", "nobody_at_all"], "note": "a secret note" });
    let answer = helper.post(&players, body.clone()).await;
    assert_eq!(
        answer.body,
        json!({ "added": 1, "already": 0, "unknown": ["nobody_at_all"] })
    );
    assert_eq!(helper.post(&players, body).await.body["already"], 1);
    let shown = helper.get(&format!("{list}?q=SECRET")).await.body;
    assert_eq!(shown["total"], 1, "{shown}");
    assert_eq!(shown["players"][0]["added_by"], "wl_helper");
    assert_eq!(
        (&shown["taken"], &shown["known"]),
        (&json!(false), &json!(false))
    );
    let past = json!({ "names": ["wl_player"], "ends_at": "2020-01-01T00:00:00Z" });
    assert_eq!(helper.post(&players, past).await.code(), "invalid_end");

    // The server hears of it, takes it, and only then the public list says so.
    let page = format!("/api/v1/public/servers/{server}/page");
    assert_eq!(player.get(&page).await.body["whitelisted"], false);
    let told = game.post("/api/v1/game/heartbeat", beat.clone()).await.body["whitelist"].clone();
    assert_eq!(told["enabled"], true);
    let taken = game.post("/api/v1/game/whitelist", json!({})).await.body;
    assert_eq!(taken["revision"], told["revision"]);
    assert_eq!(taken["message"], "Apply on our forum");
    assert_eq!(taken["players"][0]["name"], "wl_player");
    assert_eq!(taken["players"][0]["until"], Value::Null);
    assert_eq!(taken["staff"].as_array().unwrap().len(), 1);
    assert!(!taken.to_string().contains("secret"), "{taken}");
    assert_eq!(owner.get(&list).await.body["taken"], true);
    env.state.server_list.invalidate().await;
    assert_eq!(player.get(&page).await.body["whitelisted"], true);

    // A changed end, a person who leaves the panel, an account that goes: another revision each.
    let account = taken["players"][0]["account"].as_str().unwrap().to_owned();
    let one = format!("{players}/{account}");
    let until = json!({ "note": "", "ends_at": "2999-01-01T00:00:00Z" });
    let changed = owner.call(Method::PUT, &one, Some(until)).await;
    assert_eq!(changed.status, StatusCode::NO_CONTENT, "{}", changed.body);
    let mut seen = vec![taken["revision"].clone()];
    let left = format!("{people}/{}", taken["staff"][0].as_str().unwrap());
    owner.call(Method::DELETE, &left, None).await;
    seen.push(revision(&mut game, &beat).await);
    sqlx::query("DELETE FROM server_whitelist_entries WHERE server_id = $1::uuid")
        .bind(&server)
        .execute(&env.state.db)
        .await
        .unwrap();
    seen.push(revision(&mut game, &beat).await);
    assert!(seen[0] != seen[1] && seen[1] != seen[2], "{seen:?}");

    console(&mut game, &mut owner, &list).await;
    locked(&mut game, &mut owner, instance, &list).await;
}

async fn revision(game: &mut Client<'_>, beat: &Value) -> Value {
    let told = game.post("/api/v1/game/heartbeat", beat.clone()).await;
    told.body["whitelist"]["revision"].clone()
}

/// The server's console changes the same list, and the log says it was the console.
async fn console(game: &mut Client<'_>, owner: &mut Client<'_>, list: &str) {
    let change = "/api/v1/game/whitelist/change";
    let add = json!({ "action": "add", "name": "wl_player", "seconds": 3600 });
    let made = game.post(change, add).await;
    assert_eq!(made.status, StatusCode::OK, "{}", made.body);
    assert!(made.body["players"][0]["until"].is_i64(), "{}", made.body);
    // Once more, for good.
    let add = json!({ "action": "add", "name": "wl_player" });
    let made = game.post(change, add).await;
    assert_eq!(made.body["players"][0]["until"], Value::Null);
    assert_eq!(owner.get(list).await.body["players"][0]["by_console"], true);
    let unknown = json!({ "action": "add", "name": "nobody_at_all" });
    assert_eq!(game.post(change, unknown).await.code(), "no_such_account");
    let endless = json!({ "action": "add", "name": "wl_player", "seconds": i64::MAX });
    assert_eq!(game.post(change, endless).await.code(), "invalid_end");
    let remove = json!({ "action": "remove", "name": "wl_player" });
    let made = game.post(change, remove.clone()).await;
    assert_eq!(made.body["players"], json!([]));
    assert_eq!(game.post(change, remove).await.code(), "not_on_it");
    let log = owner
        .get(&list.replace("/whitelist", "/panel/log"))
        .await
        .body;
    assert_eq!(log[0]["action"], "console:whitelist.remove");
    assert_eq!(log[0]["username"], Value::Null);
}

/// A server whose server.toml keeps its whitelist: the portal's pages change nothing.
async fn locked(game: &mut Client<'_>, owner: &mut Client<'_>, instance: uuid::Uuid, list: &str) {
    let mut session = json!({ "instance_id": instance, "port": 46060, "max_players": 8, "key": "ab".repeat(32), "whitelist_locked": true });
    game.post("/api/v1/game/session", session.clone()).await;
    let off = || Some(json!({ "enabled": false }));
    let refused = owner.call(Method::PUT, list, off()).await;
    assert_eq!(refused.code(), "whitelist_locked", "{}", refused.body);
    let off_here = json!({ "action": "off" });
    let made = game.post("/api/v1/game/whitelist/change", off_here).await;
    assert_eq!(made.body["enabled"], false, "{}", made.body);
    session["whitelist_locked"] = json!(false);
    game.post("/api/v1/game/session", session).await;
    let set = owner.call(Method::PUT, list, off()).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.body);
}
