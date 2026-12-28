// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server mods blocked everywhere: only staff block and lift, the signed list says so at once, and
//! who did what is recorded.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, VerifyingKey};

use crate::support::*;

const LIST: &str = "/api/v1/mods/blocked";

/// What the signed list says, its signature checked against the published key.
async fn listed(env: &Env) -> Value {
    let mut anyone = Client::new(env, "10.0.9.9");
    let keys = anyone.get("/api/v1/downloads/keys").await.body;
    let request = anyone
        .request(Method::GET, LIST)
        .body(Body::empty())
        .unwrap();
    let reply = env.app.clone().oneshot(request).await.unwrap();
    assert_eq!(reply.status(), StatusCode::OK);
    let bytes = reply.into_body().collect().await.unwrap().to_bytes();
    let list = std::str::from_utf8(&bytes).unwrap();
    let (input, signature) = list.rsplit_once('.').unwrap();
    let (header, payload) = input.split_once('.').unwrap();
    let read = |part: &str| URL_SAFE_NO_PAD.decode(part).unwrap();
    let header: Value = serde_json::from_slice(&read(header)).unwrap();
    assert_eq!(header["typ"], "romevi-mod-blocklist+jws");
    let public: [u8; 32] = read(keys["keys"][0]["x"].as_str().unwrap())
        .try_into()
        .unwrap();
    VerifyingKey::from_bytes(&public)
        .unwrap()
        .verify_strict(
            input.as_bytes(),
            &Signature::from_slice(&read(signature)).unwrap(),
        )
        .unwrap();
    serde_json::from_slice(&read(payload)).unwrap()
}

async fn actions(env: &Env) -> Vec<String> {
    sqlx::query_scalar("SELECT action FROM audit_log WHERE action LIKE 'mod.%' ORDER BY id")
        .fetch_all(&env.state.db)
        .await
        .unwrap()
}

pub async fn blocked_mods(env: &Env) {
    let hash = "ab".repeat(32);
    let page = "https://github.com/some/benches";
    let before = listed(env).await;
    for kind in ["mods", "pages", "creators", "sources_off"] {
        assert_eq!(before[kind], json!([]), "{kind}");
    }
    assert_eq!(before["vicemods"], Value::Null);

    // A player reports a mod, and cannot block one.
    let mut player = verified(env, "10.0.9.1", "modplayer", "modplayer@example.com").await;
    let report = json!({ "name": "Benches", "sha256": hash, "page": "https://github.com/Some/Benches/releases", "server": "Vice Nights", "reason": "harmful" });
    for _ in 0..2 {
        let reply = player.post("/api/v1/mods/reports", report.clone()).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.body);
    }
    let by_file = json!({ "kind": "file", "value": hash.to_uppercase(), "name": "Benches", "why": "It steals passwords.", "reason": "Seen by two of us." });
    for path in ["/api/v1/mods/blocks", "/api/v1/mods/reports/staff"] {
        assert_eq!(player.get(path).await.status, StatusCode::FORBIDDEN);
    }
    let reply = player.post("/api/v1/mods/blocks", by_file.clone()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let mut staff = verified(env, "10.0.9.2", "modstaff", "modstaff@example.com").await;
    let role = |role: &'static str| {
        sqlx::query("UPDATE users SET roles = ARRAY[$1] WHERE username = 'modstaff'").bind(role)
    };
    role("support").execute(&env.state.db).await.unwrap();
    let queue = staff.get("/api/v1/mods/reports/staff").await.body;
    assert_eq!(queue.as_array().unwrap().len(), 1, "once while it is open");
    assert_eq!(queue[0]["page"], page);

    // On the list with the next request, under a higher serial.
    let reply = staff.post("/api/v1/mods/blocks", by_file.clone()).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let id = reply.body["id"].as_str().unwrap().to_owned();
    let again = staff.post("/api/v1/mods/blocks", by_file).await;
    assert_eq!(again.code(), "blocked");
    let by_page = json!({ "kind": "page", "value": page, "name": "Benches", "why": "The creator asked.", "reason": "By mail." });
    let reply = staff.post("/api/v1/mods/blocks", by_page).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let list = listed(env).await;
    assert_eq!(list["mods"][0]["sha256"], hash);
    assert_eq!(list["mods"][0]["why"], "It steals passwords.");
    assert_eq!(list["pages"][0]["page"], page);
    let serial = |list: &Value| list["serial"].as_i64().unwrap();
    assert_eq!(serial(&list), serial(&before) + 2);

    for wrong in [
        json!({ "kind": "file", "value": "ab", "name": "x", "why": "x", "reason": "x" }),
        json!({ "kind": "source", "value": "own", "name": "x", "why": "x", "reason": "x" }),
        json!({ "kind": "source", "value": "github", "name": "x", "why": "x", "reason": " " }),
    ] {
        let reply = staff.post("/api/v1/mods/blocks", wrong).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    }

    // Lifted once, with who and why; the entry stays for the staff.
    let lift = format!("/api/v1/mods/blocks/{id}/lift");
    let why = json!({ "reason": "A mistake." });
    let reply = staff.post(&lift, why.clone()).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    assert_eq!(staff.post(&lift, why).await.status, StatusCode::NOT_FOUND);
    let list = listed(env).await;
    assert_eq!(list["mods"], json!([]));
    assert_eq!(serial(&list), serial(&before) + 3);
    let entries = staff.get("/api/v1/mods/blocks").await.body;
    assert_eq!(entries[1]["lifted_by"], "modstaff");
    assert_eq!(entries[1]["lift_reason"], "A mistake.");

    // The sign-in at Vice Mods: an admin's alone, and only to addresses we know.
    let path = "/api/v1/mods/sign-in";
    let sign_in = json!({ "client_id": "client_01", "authorize_url": "https://api.workos.com/user_management/authorize", "token_url": "https://api.workos.com/user_management/authenticate" });
    let reply = staff.call(Method::PUT, path, Some(sign_in.clone())).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    let switch = "/api/v1/mods/vicemods";
    let reply = staff
        .call(Method::PUT, switch, Some(json!({ "on": true })))
        .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    role("admin").execute(&env.state.db).await.unwrap();
    let mut elsewhere = sign_in.clone();
    elsewhere["token_url"] = json!("https://example.com/token");
    let reply = staff.call(Method::PUT, path, Some(elsewhere)).await;
    assert_eq!(reply.code(), "invalid_address");
    let reply = staff.call(Method::PUT, path, Some(sign_in.clone())).await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    let list = listed(env).await;
    assert_eq!(list["vicemods"], sign_in);
    assert_eq!(list["sources_on"], json!(["vicemods"]));
    staff.call(Method::DELETE, path, None).await;
    let list = listed(env).await;
    assert_eq!(list["vicemods"], Value::Null);
    assert_eq!(list["sources_on"], json!([]));
    // The switch alone: players use their own tokens there.
    let reply = staff
        .call(Method::PUT, switch, Some(json!({ "on": true })))
        .await;
    assert_eq!(reply.status, StatusCode::NO_CONTENT, "{}", reply.body);
    let list = listed(env).await;
    assert_eq!(list["sources_on"], json!(["vicemods"]));
    assert_eq!(list["vicemods"], Value::Null);
    assert_eq!(staff.get(switch).await.body, json!({ "on": true }));
    assert_eq!(
        actions(env).await,
        [
            "mod.reported",
            "mod.reported",
            "mod.blocked",
            "mod.blocked",
            "mod.unblocked",
            "mod.sign_in_set",
            "mod.sign_in_cleared",
            "mod.vicemods_switched"
        ]
    );
}

/// Without a release key there is no list, rather than one nobody can check.
pub async fn blocked_mods_unsigned(env: &Env) {
    let mut anyone = Client::new(env, "10.0.9.3");
    let request = anyone
        .request(Method::GET, LIST)
        .body(Body::empty())
        .unwrap();
    let reply = env.app.clone().oneshot(request).await.unwrap();
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}
