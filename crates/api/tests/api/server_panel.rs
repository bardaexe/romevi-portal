// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// Seconds in an hour.
const HOUR: i64 = 3600;

fn hello(part: &str, instance: uuid::Uuid) -> Value {
    json!({
        "form": 1, "part": part, "instance_id": instance, "rights": ["view", "players", "power"],
        "statistics": true, "state": { "name": "Leonida Free Roam", "players": 3 }
    })
}

/// The game server's side: asks until an order comes, answers it, and gives back what it was.
async fn answers(game: &mut Client<'_>, part: &str, instance: uuid::Uuid, with: Value) -> Value {
    loop {
        let asked = game
            .post("/api/v1/game/panel/link", hello(part, instance))
            .await;
        assert_eq!(asked.status, StatusCode::OK, "{}", asked.body);
        let Some(order) = asked.body["orders"].get(0).cloned() else {
            continue;
        };
        let mut answer = with;
        answer["id"] = order["id"].clone();
        let taken = game.post("/api/v1/game/panel/answers", answer).await;
        assert_eq!(taken.status, StatusCode::NO_CONTENT, "{}", taken.body);
        return order;
    }
}

/// Links `part` and leaves once the owner's page shows the server: the request is held open, so it
/// is dropped then.
async fn linked(game: &mut Client<'_>, owner: &mut Client<'_>, panel: &str, instance: uuid::Uuid) {
    let shown = async {
        while owner.get(panel).await.body["server"].is_null() {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    };
    tokio::select! {
        held = game.post("/api/v1/game/panel/link", hello("server", instance)) => {
            assert_eq!(held.status, StatusCode::OK, "{}", held.body);
        }
        () = shown => {}
    }
}

/// The panel: orders reach the linked server and come back answered; rights decide who gives
/// which; every action is in the log and nothing it carried is.
pub async fn server_panel(env: &Env) {
    let mut owner = verified(env, "10.0.31.1", "panel_owner", "panel_owner@example.com").await;
    let mut helper = verified(env, "10.0.31.2", "panel_helper", "panel_helper@example.com").await;
    let mut stranger = verified(env, "10.0.31.3", "stranger", "stranger@example.com").await;
    let (mut game, instance, server) = running_server(env, &mut owner).await;
    let panel = format!("/api/v1/servers/{server}/panel");
    let orders = format!("{panel}/orders");
    let kick = json!({ "kind": "players.kick", "args": { "player": 7, "reason": "a secret" } });

    // Not linked: said so, and logged.
    assert_eq!(owner.get(&panel).await.body["server"], Value::Null);
    let away = owner.post(&orders, kick.clone()).await;
    assert_eq!(away.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(away.code(), "server_away");
    // The password comes first, and an order without it is not in the log.
    confirmed(&mut owner).await;
    // A download is an action wherever it begins, and its pieces are one.
    let piece = json!({ "kind": "backups.read", "args": { "name": "one.zip", "at": 1 } });
    for _ in 0..2 {
        assert_eq!(
            owner.post(&orders, piece.clone()).await.code(),
            "server_away"
        );
    }

    linked(&mut game, &mut owner, &panel, instance).await;
    let seen = owner.get(&panel).await.body;
    assert_eq!(seen["server"]["state"]["players"], 3, "{seen}");
    assert_eq!(seen["owner"], true);

    // An order, its answer, and a refusal by the server itself.
    let done = json!({ "ok": true, "result": { "left": true } });
    let (answered, order) = tokio::join!(
        owner.post(&orders, kick.clone()),
        answers(&mut game, "server", instance, done)
    );
    assert_eq!(answered.status, StatusCode::OK, "{}", answered.body);
    assert_eq!(answered.body["result"]["left"], true);
    assert_eq!(order["args"]["reason"], "a secret");
    assert_eq!(order["by"]["name"], "panel_owner");
    let no = json!({ "ok": false, "error": { "code": "not_allowed", "message": "not here" } });
    let stop = json!({ "kind": "power.stop", "args": { "seconds": 60 } });
    let (refused, _) = tokio::join!(
        owner.post(&orders, stop.clone()),
        answers(&mut game, "server", instance, no)
    );
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::CONFLICT, "not_allowed")
    );
    let unknown = json!({ "kind": "world.end", "args": {} });
    assert_eq!(owner.post(&orders, unknown).await.code(), "unknown_order");

    people(&mut owner, &mut helper, &mut stranger, &server).await;

    // What was done, by whom, on what; never what it carried.
    let log = owner.get(&format!("{panel}/log")).await.body;
    let lines: Vec<_> = log
        .as_array()
        .unwrap()
        .iter()
        .rev()
        .map(|line| {
            let word = |name: &str| line[name].as_str().unwrap().to_owned();
            (word("action"), word("target"), word("outcome"))
        })
        .collect();
    let line = |action: &str, target: &str, outcome: &str| {
        (action.to_owned(), target.to_owned(), outcome.to_owned())
    };
    assert_eq!(lines[0], line("players.kick", "player 7", "server_away"));
    assert_eq!(lines[1], line("backups.read", "one.zip", "server_away"));
    assert_eq!(lines[2], line("players.kick", "player 7", "done"));
    assert_eq!(lines[3], line("power.stop", "in 60 s", "not_allowed"));
    assert!(!log.to_string().contains("a secret"), "{log}");

    // A new key ends the link of the old one at once.
    owner
        .post(&format!("/api/v1/servers/{server}/license"), json!({}))
        .await;
    assert_eq!(owner.get(&panel).await.body["server"], Value::Null);
    let old = game
        .post("/api/v1/game/panel/link", hello("server", instance))
        .await;
    assert_eq!(old.status, StatusCode::UNAUTHORIZED);
}

/// The people the owner adds: what they may, what they may not, and that it ends.
async fn people(
    owner: &mut Client<'_>,
    helper: &mut Client<'_>,
    stranger: &mut Client<'_>,
    server: &str,
) {
    let panel = format!("/api/v1/servers/{server}/panel");
    let (orders, people) = (format!("{panel}/orders"), format!("{panel}/people"));
    assert_eq!(stranger.get(&panel).await.status, StatusCode::NOT_FOUND);
    let stop = json!({ "kind": "power.stop", "args": {} });
    let refused = stranger.post(&orders, stop.clone()).await;
    assert_eq!(refused.status, StatusCode::NOT_FOUND);

    let add = |rights: Value| json!({ "username": "panel_helper", "rights": rights });
    let wrong = owner.post(&people, add(json!(["everything"]))).await;
    assert_eq!(wrong.code(), "invalid_rights");
    let added = owner.post(&people, add(json!(["players"]))).await;
    assert_eq!(added.status, StatusCode::OK, "{}", added.body);
    assert_eq!(added.body[0]["rights"], json!(["view", "players"]));

    let shared = helper.get("/api/v1/servers/shared").await.body;
    assert_eq!(shared[0]["id"], server);
    let seen = helper.get(&panel).await.body;
    assert_eq!(seen["owner"], false);
    assert_eq!(helper.post(&orders, stop).await.code(), "right_missing");
    // Only the owner names people.
    let more = helper.post(&people, add(json!(["power"]))).await;
    assert_eq!(more.status, StatusCode::FORBIDDEN);
    let id = id_of(helper).await;
    let raise = json!({ "rights": ["power"] });
    let raised = helper
        .call(Method::PUT, &format!("{people}/{id}"), Some(raise))
        .await;
    assert_eq!(raised.status, StatusCode::FORBIDDEN);

    // They may leave by themselves.
    let left = helper
        .call(Method::DELETE, &format!("{people}/{id}"), None)
        .await;
    assert_eq!(left.status, StatusCode::NO_CONTENT, "{}", left.body);
    assert_eq!(helper.get(&panel).await.status, StatusCode::NOT_FOUND);
}

/// The hourly sums: a run replaces its own, two parts add up, and only the owner deletes them.
pub async fn server_figures(env: &Env) {
    let mut owner = verified(env, "10.0.31.11", "counter", "counter@example.com").await;
    let (mut game, _, server) = running_server(env, &mut owner).await;
    let hour = time::OffsetDateTime::now_utc().unix_timestamp() / HOUR;
    let (run, keeper) = (uuid::Uuid::new_v4(), uuid::Uuid::new_v4());
    let path = "/api/v1/game/panel/figures";
    for joined in [2, 5] {
        let sums = json!({ "hour": hour, "seconds": 600, "players_max": 4, "joined": joined });
        let sent = game
            .post(path, json!({ "run": run, "hours": [sums] }))
            .await;
        assert_eq!(sent.status, StatusCode::NO_CONTENT, "{}", sent.body);
    }
    let crash = json!({ "hour": hour, "crashes": 1 });
    // Too long ago: left out.
    let old = json!({ "hour": hour - 24 * 30, "crashes": 9 });
    game.post(path, json!({ "run": keeper, "hours": [crash, old] }))
        .await;
    let negative = json!({ "run": run, "hours": [{ "hour": hour, "joined": -1 }] });
    assert_eq!(game.post(path, negative).await.code(), "invalid_figures");

    let figures = format!("/api/v1/servers/{server}/panel/figures?days=1");
    let shown = owner.get(&figures).await.body;
    assert_eq!(shown.as_array().unwrap().len(), 1, "{shown}");
    assert_eq!(shown[0]["joined"], 5);
    assert_eq!(shown[0]["crashes"], 1);
    let gone = owner.call(Method::DELETE, &figures, None).await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT);
    assert_eq!(owner.get(&figures).await.body, json!([]));
}
