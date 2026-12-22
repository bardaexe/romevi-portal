// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use std::collections::HashMap;

use romevi_portal_api::features::guard;
use romevi_portal_api::platform::config::GuardConfig;

use crate::support::*;

/// A game server's sign-in key; any 64 hex digits do.
const AUDIENCE: &str = "cdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcdcd";
const CREDENTIAL: &str = "guard-credential-for-tests";

/// What the portal asked the service: method, path with its query, the staff headers, the body.
#[derive(Clone)]
pub struct Asked {
    method: String,
    path: String,
    staff: Option<(String, String)>,
    /// Everyone who may review, by account id.
    reviewers: Option<String>,
    body: Value,
}

/// A stand-in for the guard service: it answers what the test put in for a path, else an empty
/// object, and nothing at all while it is `down`.
#[derive(Clone, Default)]
pub struct FakeGuard {
    answers: Arc<Mutex<HashMap<String, (u16, Value)>>>,
    asked: Arc<Mutex<Vec<Asked>>>,
    down: Arc<Mutex<bool>>,
}

impl FakeGuard {
    fn answer(&self, path: &str, status: u16, body: Value) {
        let mut answers = self.answers.lock().unwrap();
        answers.insert(path.into(), (status, body));
    }

    fn set_down(&self, down: bool) {
        *self.down.lock().unwrap() = down;
    }

    /// The latest request whose path starts with `path`.
    fn last(&self, path: &str) -> Asked {
        let asked = self.asked.lock().unwrap();
        let found = asked.iter().rev().find(|one| one.path.starts_with(path));
        found.expect("the service was asked").clone()
    }

    fn times(&self, path: &str) -> usize {
        let asked = self.asked.lock().unwrap();
        asked.iter().filter(|one| one.path == path).count()
    }

    fn reply(&self, asked: Asked) -> (StatusCode, axum::Json<Value>) {
        if *self.down.lock().unwrap() {
            return (StatusCode::BAD_GATEWAY, axum::Json(Value::Null));
        }
        let answers = self.answers.lock().unwrap();
        let (status, body) = answers
            .get(&asked.path)
            .cloned()
            .unwrap_or((200, json!({})));
        drop(answers);
        self.asked.lock().unwrap().push(asked);
        (StatusCode::from_u16(status).unwrap(), axum::Json(body))
    }
}

/// Starts the stand-in on the loopback; it and the portal's configuration for it.
pub async fn fake_guard() -> (FakeGuard, GuardConfig) {
    let service = FakeGuard::default();
    let replying = service.clone();
    let app = Router::new().fallback(
        move |method: Method, uri: axum::http::Uri, headers: HeaderMap, body: axum::body::Bytes| {
            let replying = replying.clone();
            async move {
                assert_eq!(headers["authorization"], format!("Bearer {CREDENTIAL}"));
                let header = |name: &str| Some(headers.get(name)?.to_str().ok()?.to_owned());
                let path = uri.path_and_query().unwrap().as_str();
                replying.reply(Asked {
                    method: method.to_string(),
                    path: path.strip_prefix("/v1").unwrap().to_owned(),
                    staff: header("x-guard-role").zip(header("x-guard-only-staff")),
                    reviewers: header("x-guard-reviewers"),
                    body: serde_json::from_slice(&body).unwrap_or(Value::Null),
                })
            }
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let config = GuardConfig {
        url,
        credential: CREDENTIAL.to_owned().into(),
    };
    (service, config)
}

/// The website's `/privacy.json` on the loopback: its address.
pub async fn privacy_file() -> String {
    let page = json!({ "version": 3, "covers": ["pc_check"] });
    let app = Router::new().fallback(move || async move { axum::Json(page.clone()) });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/privacy.json", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    url
}

async fn join(launcher: &mut Client<'_>, server: Option<&str>) -> Answer {
    let body = json!({ "audience": AUDIENCE, "server": server });
    launcher.post("/api/v1/launcher/join", body).await
}

/// The claims of the ticket in a join's answer.
fn claims(joined: &Answer) -> Value {
    assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
    let ticket = joined.body["ticket"].as_str().unwrap();
    let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(ticket.split('.').nth(1).unwrap())
        .unwrap();
    serde_json::from_slice(&claims).unwrap()
}

async fn sql(env: &Env, statement: &str) {
    sqlx::query(statement).execute(&env.state.db).await.unwrap();
}

async fn count(env: &Env, from: &str) -> i64 {
    sqlx::query_scalar(&format!("SELECT count(*) FROM {from}"))
        .fetch_one(&env.state.db)
        .await
        .unwrap()
}

async fn set_roles(env: &Env, username: &str, roles: &str) {
    let set = format!("UPDATE users SET roles = '{{{roles}}}' WHERE username = '{username}'");
    sql(env, &set).await;
}

/// A server and its game client, running with the server key `key`.
async fn running<'a>(
    env: &'a Env,
    owner: &mut Client<'a>,
    project_test: bool,
    key: &str,
    guard: Option<&str>,
) -> (Client<'a>, String) {
    let new = json!({ "name": "Some server", "project_test": project_test });
    let made = owner.post("/api/v1/servers", new).await;
    assert_eq!(made.status, StatusCode::CREATED, "{}", made.body);
    assert_eq!(made.body["server"]["project_test"], project_test);
    assert_eq!(made.body["server"]["listed"], !project_test);
    let mut game = Client::new(env, "203.0.113.30");
    let license = made.body["license_key"].as_str().unwrap();
    game.auth = Some(format!("License {license}"));
    let session = json!({
        "instance_id": uuid::Uuid::new_v4(), "port": 46060, "max_players": 8, "key": key,
        "guard": guard.unwrap_or_default(),
    });
    let session = game.post("/api/v1/game/session", session).await;
    assert_eq!(session.status, StatusCode::OK, "{}", session.body);
    let id = made.body["server"]["id"].as_str().unwrap().to_owned();
    (game, id)
}

/// A portal without the service works as before: the ticket has the claims it always had.
pub async fn without_a_guard_service(env: &Env) {
    let mut owner = verified(env, "10.0.30.1", "plain", "plain@example.com").await;
    let (mut game, server) =
        running(env, &mut owner, false, &"a1".repeat(32), Some("strict")).await;
    let (mut browser, mut launcher, _) = launcher_player(env, "visitor", "10.0.30.2").await;
    let joined = join(&mut launcher, Some(&server)).await;
    let mut names: Vec<String> = claims(&joined)
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect();
    names.sort();
    let always = "aud exp iat iss jti key name nickname roles sub trusted";
    assert_eq!(names.join(" "), always);
    assert_eq!(joined.body["guard"], "none");
    assert_eq!(joined.body["project_test"], false);

    let unavailable = [
        launcher
            .post("/api/v1/launcher/guard/session", json!({}))
            .await,
        browser.get("/api/v1/account/standing").await,
        game.get("/api/v1/game/guard/sessions").await,
    ];
    for answer in unavailable {
        assert_eq!(answer.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(answer.code(), "guard_unavailable");
    }
    set_roles(env, "visitor", "admin").await;
    let status = browser.get("/api/v1/admin/guard/status").await;
    let expected = json!({ "configured": false, "connected": false, "service": null });
    assert_eq!(status.body, expected);
    // Nothing is kept for a service there never was.
    let gone = json!({ "confirm": "plain", "password": "a long enough password" });
    let gone = owner
        .call(Method::DELETE, "/api/v1/account", Some(gone))
        .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
    assert_eq!(count(env, "guard_deletions").await, 0);
}

/// Project test servers are the portal's own rule: they work without the service.
pub async fn project_test_servers(env: &Env) {
    let mut owner = verified(env, "10.0.31.1", "tester", "tester@example.com").await;
    let new = json!({ "name": "Tests", "project_test": true });
    let refused = owner.post("/api/v1/servers", new).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    set_roles(env, "tester", "developer").await;
    let (_, public) = running(env, &mut owner, false, &"b1".repeat(32), None).await;
    let test_key = "b2".repeat(32);
    let (_, test) = running(env, &mut owner, true, &test_key, None).await;

    // The mark never changes, and the server never gets into the list.
    for (server, change) in [
        (&public, json!({ "project_test": true })),
        (&test, json!({ "project_test": false })),
        (&test, json!({ "project_test": null, "listed": true })),
        (&test, json!({ "listed": true })),
    ] {
        let path = format!("/api/v1/servers/{server}");
        let answer = owner.call(Method::PATCH, &path, Some(change.clone())).await;
        if change["project_test"].is_boolean() {
            assert_eq!(answer.code(), "project_test_fixed", "{change}");
        }
        let now = owner.get(&path).await.body;
        assert_eq!(now["project_test"], *server == test, "{change}");
        assert_eq!(now["listed"], *server == public, "{change}");
    }
    let page = format!("/api/v1/public/servers/{test}/page");
    assert_eq!(owner.get(&page).await.status, StatusCode::NOT_FOUND);

    let (_, mut launcher, player) = launcher_player(env, "joining", "10.0.31.2").await;
    let punch = json!({ "server_id": test, "address": "10.0.31.2:5000" });
    let punch = launcher.post("/api/v1/launcher/punches", punch).await;
    assert_ne!(punch.status, StatusCode::ACCEPTED);

    // Only developers, only while the owner is one too, and only this server's ticket says so.
    let refused = join(&mut launcher, Some(&test)).await;
    assert_eq!(refused.code(), "developers_only");
    set_roles(env, "joining", "developer").await;
    let joined = join(&mut launcher, Some(&test)).await;
    let ticket = claims(&joined);
    assert_eq!(ticket["project_test"], true);
    assert_eq!(ticket["server"], test);
    assert_eq!(ticket["key"], test_key);
    assert_eq!(joined.body["project_test"], true);
    let ordinary = claims(&join(&mut launcher, Some(&public)).await);
    assert!(ordinary["project_test"].is_null(), "{ordinary}");
    assert!(claims(&join(&mut launcher, None).await)["project_test"].is_null());
    let recorded = format!(
        "audit_log WHERE action = 'guard.project_test_join' AND user_id = '{player}' \
         AND detail ->> 'level' = 'no guard' AND detail ->> 'server_id' = '{test}'"
    );
    assert_eq!(count(env, &recorded).await, 1);

    // A test server that shows a public server's key can't get a ticket that server would take.
    let showing = |key: &str| {
        format!(
            "UPDATE server_leases SET transport_key = decode('{key}', 'hex') WHERE server_id = '{test}'"
        )
    };
    sql(env, &showing(&"b1".repeat(32))).await;
    let refused = join(&mut launcher, Some(&test)).await;
    assert_eq!(refused.code(), "server_not_running");
    sql(env, &showing(&test_key)).await;
    assert_eq!(
        join(&mut launcher, Some(&test)).await.status,
        StatusCode::OK
    );
    set_roles(env, "tester", "").await;
    let refused = join(&mut launcher, Some(&test)).await;
    assert_eq!(refused.code(), "developers_only");
}

pub async fn with_a_guard_service(env: &Env, service: &FakeGuard) {
    let mut owner = verified(env, "10.0.32.1", "guarded", "guarded@example.com").await;
    set_roles(env, "guarded", "developer").await;
    let (mut game, asking) =
        running(env, &mut owner, false, &"c1".repeat(32), Some("standard")).await;
    let (_, test) = running(env, &mut owner, true, &"c2".repeat(32), None).await;
    let (_, plain) = running(env, &mut owner, false, &"c3".repeat(32), None).await;
    let owner_id = id_of(&mut owner).await;
    let (mut browser, mut launcher, player) = launcher_player(env, "suspect", "10.0.32.2").await;

    // Clear: the ticket says what the service said, and the service knows the ticket.
    let session = uuid::Uuid::new_v4();
    let clear = json!({
        "verdict": "clear", "level": "unattested", "platform": "windows", "session": session,
    });
    service.answer("/joins", 200, clear.clone());
    let joined = join(&mut launcher, Some(&asking)).await;
    let ticket = claims(&joined);
    assert_eq!(ticket["guard"], "unattested");
    assert_eq!(ticket["platform"], "windows");
    assert_eq!(ticket["gsid"], json!(session));
    assert!(ticket["project_test"].is_null());
    let asked = service.last("/joins").body;
    assert_eq!(asked["ticket"], ticket["jti"]);
    assert_eq!(asked["account"], player);
    assert_eq!(asked["server"], asking);
    assert_eq!(asked["owner"], owner_id);
    assert_eq!(
        (&asked["issue"], &asked["project_test"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(asked["asks"], true);
    assert!(ticket["guard_pass"].is_null() && joined.body["guard_pass_until"].is_null());

    // A pass is in the ticket beside the level, and the player hears until when.
    let mut pass = clear.clone();
    pass["pass_until"] = json!(1_900_000_000);
    service.answer("/joins", 200, pass);
    let joined = join(&mut launcher, Some(&asking)).await;
    let ticket = claims(&joined);
    assert_eq!(ticket["guard"], "unattested");
    assert_eq!(ticket["guard_pass"], 1_900_000_000);
    assert_eq!(joined.body["guard_pass_until"], 1_900_000_000);
    let checking = json!({ "error": { "code": "guard_checking", "message": "again in a moment" } });
    service.answer("/joins", 409, checking);
    let again = join(&mut launcher, Some(&asking)).await;
    assert_eq!(again.status, StatusCode::CONFLICT);
    assert_eq!(again.code(), "guard_checking");
    service.answer("/joins", 200, clear.clone());
    join(&mut launcher, Some(&plain)).await;
    assert_eq!(service.last("/joins").body["asks"], false);

    // Bans come first, on a test server too; a refused tester gets no ticket recorded.
    let refused = join(&mut launcher, Some(&test)).await;
    assert_eq!(refused.code(), "developers_only");
    let asked = service.last("/joins").body;
    assert_eq!(
        (&asked["issue"], &asked["project_test"]),
        (&json!(false), &json!(true))
    );
    let notice = json!({ "number": 7, "reason": "Unfair play.", "hardware": false });
    let banned = json!({ "verdict": "banned", "notice": notice });
    service.answer("/joins", 200, banned.clone());
    set_roles(env, "suspect", "developer").await;
    for server in [Some(&asking), Some(&test), Some(&plain), None] {
        let refused = join(&mut launcher, server.map(String::as_str)).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        assert_eq!(refused.code(), "banned");
        let notice = &refused.body["error"]["notice"];
        assert_eq!(notice["number"], 7);
        let form = "http://localhost:5173/bans?case=7";
        assert_eq!(notice["appeal_url"], form);
    }
    assert_eq!(
        count(env, "audit_log WHERE action = 'guard.project_test_join'").await,
        0
    );
    service.answer(
        "/joins",
        200,
        json!({ "verdict": "banned_here", "notice": notice }),
    );
    let refused = join(&mut launcher, Some(&asking)).await;
    assert_eq!(refused.code(), "banned_here");
    service.answer("/joins", 200, json!({ "surprise": true }));
    let refused = join(&mut launcher, Some(&asking)).await;
    assert_eq!(
        refused.code(),
        "guard_unavailable",
        "an unreadable answer lets nobody in"
    );

    // Down: servers that ask for the anti-cheat take nobody, the others work.
    service.set_down(true);
    let refused = join(&mut launcher, Some(&asking)).await;
    assert_eq!(refused.status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(refused.code(), "guard_unavailable");
    assert!(claims(&join(&mut launcher, Some(&plain)).await)["guard"].is_null());
    service.set_down(false);

    // The guard's own bytes go through unread.
    service.answer("/sessions", 200, clear);
    let opened = launcher
        .post("/api/v1/launcher/guard/session", json!({ "sealed": 1 }))
        .await;
    assert_eq!(opened.body["session"], json!(session));
    let asked = service.last("/sessions").body;
    let given = base64::engine::general_purpose::STANDARD
        .decode(asked["body"].as_str().unwrap())
        .unwrap();
    assert_eq!(given, br#"{"sealed":1}"#);
    assert_eq!(asked["address"], "10.0.32.2");
    service.answer("/sessions", 200, banned);
    let refused = launcher
        .post("/api/v1/launcher/guard/session", json!({}))
        .await;
    assert_eq!(refused.code(), "banned");

    // A server's ban: the portal says which server and whose, whatever the request claims.
    let bans = format!("/servers/{asking}/bans");
    service.answer(&bans, 201, json!({ "id": session, "number": 3 }));
    let ban = json!({ "account": player, "hardware": true, "source": "owner", "owner": player });
    let placed = game.post("/api/v1/game/guard/bans", ban).await;
    assert_eq!(placed.status, StatusCode::CREATED, "{}", placed.body);
    assert_eq!(service.last(&bans).body["owner"], owner_id);
    let unban = format!("/api/v1/game/guard/bans/{session}");
    let lifted = game.call(Method::DELETE, &unban, None).await;
    assert_eq!(lifted.status, StatusCode::NO_CONTENT);
    assert_eq!(service.last(&format!("{bans}/{session}")).method, "DELETE");

    // The player's own page, and a refusal passed on as it is.
    let appeals = format!("/accounts/{player}/appeals");
    let open = json!({ "error": { "code": "appeal_open", "message": "Still being read." } });
    service.answer(&appeals, 409, open);
    let appeal = json!({ "ban": 7, "body": "It was not me." });
    let refused = browser.post("/api/v1/account/appeals", appeal).await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.code(), "appeal_open");
    assert_eq!(refused.body["error"]["message"], "Still being read.");
}

pub async fn staff_and_the_guard_service(env: &Env, service: &FakeGuard) {
    let mut admin = verified(env, "10.0.33.1", "chief", "chief@example.com").await;
    let mut reviewer = verified(env, "10.0.33.2", "judge", "judge@example.com").await;
    set_roles(env, "chief", "admin").await;
    let reviewer_id = id_of(&mut reviewer).await;
    let cases = "/api/v1/admin/guard/cases";
    let waves = "/api/v1/admin/guard/waves";
    set_roles(env, "judge", "support,developer").await;
    assert_eq!(reviewer.get(cases).await.status, StatusCode::FORBIDDEN);
    assert_eq!(admin.get(cases).await.status, StatusCode::OK);
    let alone = service.last("/staff/cases").staff;
    assert_eq!(alone, Some(("admin".into(), "1".into())), "the only one");

    let path = format!("/api/v1/admin/guard/reviewers/{reviewer_id}");
    let body = Some(json!({ "reviewer": true }));
    let own = reviewer.call(Method::PUT, &path, body.clone()).await;
    assert_eq!(own.status, StatusCode::FORBIDDEN);
    let set = admin.call(Method::PUT, &path, body).await;
    assert_eq!(set.status, StatusCode::NO_CONTENT, "{}", set.body);
    let listed = admin.get("/api/v1/admin/guard/reviewers").await.body;
    assert_eq!(listed.as_array().unwrap().len(), 2);

    let asked = format!("{cases}?state=open");
    assert_eq!(reviewer.get(&asked).await.status, StatusCode::OK);
    let last = service.last("/staff/cases?state=open");
    assert_eq!(last.staff, Some(("reviewer".into(), "0".into())));
    // Being a reviewer shows in no role a game server could read.
    let me = reviewer.get("/api/v1/auth/me").await.body;
    assert!(!me["user"]["roles"].to_string().contains("reviewer"));
    assert_eq!(me["user"]["guard_reviewer"], true);
    // A reviewer prepares; only an admin approves, and a reviewer is no second admin.
    let approve = format!("{cases}/{}/approve", uuid::Uuid::new_v4());
    let note = json!({ "note": "Seen twice." });
    let refused = reviewer.post(&approve, note.clone()).await;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let approved = admin.post(&approve, note).await;
    assert_eq!(approved.status, StatusCode::OK, "{}", approved.body);
    let only_admin = Some(("admin".into(), "1".into()));
    assert_eq!(service.last("/staff/cases/").staff, only_admin);
    let answered = "/api/v1/admin/guard/appeals?state=answered";
    assert_eq!(reviewer.get(answered).await.status, StatusCode::OK);
    let last = service.last("/staff/appeals?state=answered");
    assert_eq!(last.staff, Some(("reviewer".into(), "0".into())));
    // A reviewer turns an appeal down or prepares a lift; lifting itself needs an admin.
    let appeal = format!("/api/v1/admin/guard/appeals/{}", uuid::Uuid::new_v4());
    let (decide, prepare, confirm) = (
        format!("{appeal}/decide"),
        format!("{appeal}/prepare"),
        format!("{appeal}/confirm"),
    );
    let upheld = json!({ "outcome": "upheld", "reply": "It stays." });
    let lifted = json!({ "outcome": "lifted", "reply": "Welcome back.", "reason": "Sold PC." });
    let by_reviewer = Some(("reviewer".into(), "0".into()));
    for (path, body) in [(&decide, &upheld), (&prepare, &lifted)] {
        let passed = reviewer.post(path, body.clone()).await;
        assert_eq!(passed.status, StatusCode::OK, "{}", passed.body);
        assert_eq!(service.last("/staff/appeals/").staff, by_reviewer);
    }
    for (path, body) in [(&decide, &lifted), (&confirm, &json!({ "prepared": 1 }))] {
        let refused = reviewer.post(path, body.clone()).await;
        assert_eq!(refused.status, StatusCode::FORBIDDEN);
        let passed = admin.post(path, body.clone()).await;
        assert_eq!(passed.status, StatusCode::OK, "{}", passed.body);
        assert_eq!(service.last("/staff/appeals/").staff, only_admin);
    }
    // The service hears who could answer: the admin and the reviewer, nobody else.
    let mut could = [id_of(&mut admin).await, reviewer_id.clone()];
    could.sort();
    let told = service.last("/staff/appeals/").reviewers.unwrap();
    let mut told: Vec<&str> = told.split(',').collect();
    told.sort_unstable();
    assert_eq!(told, could);
    // The names behind the service's ids are the portal's to give, to staff only.
    let names = "/api/v1/admin/guard/names";
    let made = admin
        .post("/api/v1/servers", json!({ "name": "Named" }))
        .await;
    let server = made.body["server"]["id"].as_str().unwrap().to_owned();
    let nobody = uuid::Uuid::new_v4();
    let ids = json!({ "accounts": [reviewer_id, nobody], "servers": [server, nobody] });
    let named = reviewer.post(names, ids.clone()).await;
    assert_eq!(named.status, StatusCode::OK, "{}", named.body);
    let mut expected = json!({ "accounts": {}, "servers": {} });
    expected["accounts"][reviewer_id.to_string()] = json!("judge");
    expected["servers"][&server] = json!("Named");
    assert_eq!(named.body, expected, "one that is gone is left out");
    assert_eq!(service.times("/names"), 0);
    let mut player = verified(env, "10.0.33.3", "nosy", "nosy@example.com").await;
    assert_eq!(player.post(names, ids).await.status, StatusCode::FORBIDDEN);
    let many = json!({ "accounts": vec![nobody; 501] });
    assert_eq!(admin.post(names, many).await.code(), "too_many");
    // Waves and lifting are for admins.
    assert_eq!(reviewer.get(waves).await.status, StatusCode::FORBIDDEN);
    let start = reviewer.post(waves, json!({})).await;
    assert_eq!(start.status, StatusCode::FORBIDDEN);
    assert_eq!(admin.post(waves, json!({})).await.status, StatusCode::OK);
    assert_eq!(service.last("/staff/waves").method, "POST");
    let recorded = "audit_log WHERE action = 'guard.staff' AND detail ->> 'path' = '/staff/waves'";
    assert_eq!(count(env, recorded).await, 1);
    collecting(env, service, &mut admin, &mut reviewer).await;

    // A release run's note: carried with the release token, unread, to a service that checks it.
    let mut tool = Client::new(env, "10.0.33.9");
    let notes = "/api/v1/releases/notes";
    let note = json!({ "note": "a.b.c" });
    assert_eq!(
        tool.post(notes, note.clone()).await.status,
        StatusCode::UNAUTHORIZED
    );
    tool.auth = Some("Bearer release-token-for-tests".into());
    service.answer("/release-notes", 200, json!({ "entered": 2 }));
    let entered = tool.post(notes, note.clone()).await;
    assert_eq!(entered.body["entered"], 2, "{}", entered.body);
    assert_eq!(service.last("/release-notes").body, note);

    // What is stored about an account: an admin's, and each look is recorded.
    let stored = format!("/api/v1/admin/guard/accounts/{reviewer_id}/stored");
    let asked = format!("/staff/accounts/{reviewer_id}/stored");
    assert_eq!(reviewer.get(&stored).await.status, StatusCode::FORBIDDEN);
    assert_eq!(service.times(&asked), 0);
    service.answer(&asked, 200, json!({ "identifiers": 5 }));
    assert_eq!(admin.get(&stored).await.body["identifiers"], 5);
    let looked = format!(
        "audit_log WHERE action = 'guard.stored_read' AND detail ->> 'user_id' = '{reviewer_id}'"
    );
    assert_eq!(count(env, &looked).await, 1);
    let status = reviewer.get("/api/v1/admin/guard/status").await;
    assert_eq!(status.body["connected"], true);
}

/// The switches for what is read about a PC: an admin's, only with the privacy page, and recorded.
async fn collecting(
    env: &Env,
    service: &FakeGuard,
    admin: &mut Client<'_>,
    reviewer: &mut Client<'_>,
) {
    let path = "/api/v1/admin/guard/collecting";
    let wanted =
        |pc_check, identifiers| json!({ "pc_check": pc_check, "identifiers": identifiers });
    let is = |pc_check, identifiers, text: Value| {
        let mut now = wanted(pc_check, identifiers);
        now["privacy_text"] = text;
        service.answer("/staff/collecting", 200, now);
    };
    is(false, false, Value::Null);
    assert_eq!(admin.get(path).await.body["pc_check"], false);
    for answer in [
        reviewer.get(path).await,
        reviewer.post(path, wanted(true, false)).await,
    ] {
        assert_eq!(answer.status, StatusCode::FORBIDDEN);
    }

    // The page the tests' website shows names the PC check only.
    let refused = admin.post(path, wanted(true, true)).await;
    assert_eq!(refused.status, StatusCode::CONFLICT);
    assert_eq!(refused.code(), "privacy_page_first");
    assert_eq!(service.last("/staff/collecting").method, "GET");
    let on = admin.post(path, wanted(true, false)).await;
    assert_eq!(on.status, StatusCode::OK, "{}", on.body);
    let sent = service.last("/staff/collecting");
    assert_eq!(sent.method, "POST");
    assert_eq!(sent.staff.unwrap().0, "admin");
    assert_eq!(sent.body["privacy_text"], "3");

    // What is on stays under its version, and going off asks for no page.
    is(true, true, json!("2"));
    admin.post(path, wanted(false, true)).await;
    assert_eq!(service.last("/staff/collecting").body["privacy_text"], "2");
    admin.post(path, wanted(false, false)).await;
    let off = service.last("/staff/collecting").body;
    assert_eq!(
        (&off["pc_check"], &off["privacy_text"]),
        (&json!(false), &Value::Null)
    );
    let recorded = "audit_log WHERE action = 'guard.collecting'";
    assert_eq!(count(env, recorded).await, 3);
    let first = format!("{recorded} AND detail ->> 'privacy_text' = '3' AND user_id IS NOT NULL");
    assert_eq!(count(env, &first).await, 1);
}

/// Bans hold while the service is down, and deleted accounts are passed on until it hears of them.
pub async fn following_the_guard_service(env: &Env, service: &FakeGuard) {
    let (mut browser, mut launcher, player) = launcher_player(env, "followed", "10.0.34.1").await;
    let step = async || {
        let guard = env.state.guard.as_ref().unwrap();
        guard::step(&env.state, guard).await.unwrap();
    };
    let change = |number: i64, account: &str, case: Option<i64>| {
        let since = case.map(|_| "2027-03-10T12:00:00Z");
        json!({ "number": number, "account": account, "case_number": case, "since": since, "category": null })
    };
    let stranger = uuid::Uuid::new_v4().to_string();
    service.answer(
        "/standings?after=0",
        200,
        json!([change(4, &player, Some(9)), change(5, &stranger, Some(10))]),
    );
    service.answer("/standings?after=5", 200, json!([]));
    step().await;
    assert_eq!(count(env, "account_standing").await, 1);
    service.set_down(true);
    let refused = join(&mut launcher, None).await;
    assert_eq!(refused.code(), "banned");
    assert_eq!(refused.body["error"]["notice"]["number"], 9);
    step().await;

    // Lifted: followed too, and an old answer that comes late changes nothing.
    service.set_down(false);
    service.answer("/standings?after=5", 200, json!([change(6, &player, None)]));
    service.answer("/standings?after=6", 200, json!([]));
    step().await;
    sql(env, "UPDATE guard_sync SET last_change = 0").await;
    service.answer(
        "/standings?after=0",
        200,
        json!([change(4, &player, Some(9))]),
    );
    service.answer("/standings?after=4", 200, json!([]));
    step().await;
    service.set_down(true);
    assert_eq!(join(&mut launcher, None).await.status, StatusCode::OK);

    // Deleted while the service is down: told once it is back.
    let body = json!({ "confirm": "followed", "password": "a long enough password" });
    let gone = browser
        .call(Method::DELETE, "/api/v1/account", Some(body))
        .await;
    assert_eq!(gone.status, StatusCode::NO_CONTENT, "{}", gone.body);
    step().await;
    assert_eq!(count(env, "guard_deletions").await, 1);
    service.set_down(false);
    step().await;
    step().await;
    assert!(service.times(&format!("/accounts/{player}")) >= 1);
    assert_eq!(count(env, "guard_deletions").await, 0);
    assert_eq!(count(env, "account_standing").await, 0);
}
