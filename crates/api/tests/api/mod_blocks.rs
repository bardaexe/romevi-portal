// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server mods blocked everywhere: only staff block and lift, the signed list says so at once, and
//! who did what is recorded.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, VerifyingKey};

use crate::support::*;

const LIST: &str = "/api/v1/public/mod-blocks";

/// What the signed list says, its signature checked against the published key.
async fn listed(env: &Env) -> Value {
    let mut anyone = Client::new(env, "10.0.9.9");
    let keys = anyone.get("/api/v1/downloads/keys").await.body;
    let reply = anyone.get(LIST).await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let (input, signature) = reply.body["list"]
        .as_str()
        .unwrap()
        .rsplit_once('.')
        .unwrap();
    let (header, payload) = input.split_once('.').unwrap();
    let read = |part: &str| URL_SAFE_NO_PAD.decode(part).unwrap();
    let header: Value = serde_json::from_slice(&read(header)).unwrap();
    assert_eq!(header["typ"], "romevi-mod-blocks+jws");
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
    let before = listed(env).await;
    assert_eq!(
        (&before["files"], &before["mods"]),
        (&json!({}), &json!({}))
    );
    assert_eq!(
        before["expires_at"].as_i64().unwrap() - before["issued_at"].as_i64().unwrap(),
        86_400
    );

    // A player reports a mod, and cannot block one.
    let mut player = verified(env, "10.0.9.1", "modplayer", "modplayer@example.com").await;
    let report = json!({ "name": "Benches", "sha256": hash, "mod": "https://github.com/Some/Benches", "server": "Vice Nights", "reason": "harmful" });
    for _ in 0..2 {
        let reply = player.post("/api/v1/mods/reports", report.clone()).await;
        assert_eq!(reply.status, StatusCode::ACCEPTED, "{}", reply.body);
    }
    let by_file = json!({ "sha256": hash.to_uppercase(), "name": "Benches", "why": "harmful", "reason": "Steals passwords." });
    for path in ["/api/v1/mods/blocks", "/api/v1/mods/reports/staff"] {
        assert_eq!(player.get(path).await.status, StatusCode::FORBIDDEN);
    }
    let reply = player.post("/api/v1/mods/blocks", by_file.clone()).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let mut staff = verified(env, "10.0.9.2", "modstaff", "modstaff@example.com").await;
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'modstaff'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let queue = staff.get("/api/v1/mods/reports/staff").await.body;
    assert_eq!(queue.as_array().unwrap().len(), 1, "once while it is open");
    assert_eq!(queue[0]["mod"], "github:some/benches");

    // By its file, and by its source: on the list with the next request.
    let reply = staff.post("/api/v1/mods/blocks", by_file.clone()).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let id = reply.body["id"].as_str().unwrap().to_owned();
    let again = staff.post("/api/v1/mods/blocks", by_file).await;
    assert_eq!(again.code(), "blocked");
    let by_source = json!({ "mod": "github:Some/Benches", "name": "Benches", "why": "rights", "reason": "The creator asked." });
    let reply = staff.post("/api/v1/mods/blocks", by_source).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let list = listed(env).await;
    assert_eq!(list["files"], json!({ hash.as_str(): "harmful" }));
    assert_eq!(list["mods"], json!({ "github:some/benches": "rights" }));

    // Neither, both, and an unknown reason are refused.
    for wrong in [
        json!({ "name": "x", "why": "other", "reason": "x" }),
        json!({ "name": "x", "why": "other", "reason": "x", "sha256": hash, "mod": "github:a/b" }),
        json!({ "name": "x", "why": "bored", "reason": "x", "mod": "github:a/b" }),
        json!({ "name": "x", "why": "other", "reason": " ", "mod": "github:a/b" }),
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
    assert_eq!(listed(env).await["files"], json!({}));
    let entries = staff.get("/api/v1/mods/blocks").await.body;
    assert_eq!(entries[1]["lifted_by"], "modstaff");
    assert_eq!(entries[1]["lift_reason"], "A mistake.");
    assert_eq!(
        actions(env).await,
        [
            "mod.reported",
            "mod.reported",
            "mod.blocked",
            "mod.blocked",
            "mod.unblocked"
        ]
    );
}

/// Without a release key there is no list, rather than one nobody can check.
pub async fn blocked_mods_unsigned(env: &Env) {
    let mut anyone = Client::new(env, "10.0.9.3");
    let reply = anyone.get(LIST).await;
    assert_eq!(reply.status, StatusCode::SERVICE_UNAVAILABLE);
}
