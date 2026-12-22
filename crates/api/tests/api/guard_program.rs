// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The anti-cheat's program reaches the launcher, and nobody finds it among the downloads.

use crate::support::*;

const PROGRAM: &str = "/api/v1/launcher/guard/program";

/// Publishes a program on `channel`; the release's id.
async fn publish(env: &Env, channel: &str, version: &str) -> String {
    let file = "romevi-guard-windows.zip";
    let key = format!("releases/guard/{channel}/windows/{version}/{file}");
    let bytes = version.as_bytes().to_vec();
    env.state.storage.put(&key, bytes).await.unwrap();
    let mut tool = Client::new(env, "10.0.15.1");
    tool.auth = Some("Bearer release-token-for-tests".into());
    let release = json!({ "product": "guard", "channel": channel, "platform": "windows", "version": version,
        "file_name": file, "storage_key": key, "size": 5, "sha256": "ab".repeat(32) });
    let reply = tool.post("/api/v1/releases", release).await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    reply.body["id"].as_str().unwrap().to_owned()
}

pub async fn guard_program(env: &Env) {
    let mut browser = verified(env, "10.0.15.2", "guarded", "guarded@example.com").await;
    let (token, _) = launcher_tokens(env, &mut browser, "10.0.15.2").await;
    let mut launcher = Client::new(env, "10.0.15.2");
    launcher.auth = Some(format!("Bearer {token}"));
    let file = format!("{PROGRAM}/file");
    let none = launcher.get(PROGRAM).await;
    assert_eq!((none.status, &none.body), (StatusCode::OK, &Value::Null));
    assert_eq!(launcher.get(&file).await.status, StatusCode::NOT_FOUND);

    let ids = [
        publish(env, "release", "0.1.0").await,
        publish(env, "release", "0.2.0").await,
        publish(env, "dev", "0.3.0").await,
    ];
    let newest = launcher.get(PROGRAM).await;
    assert_eq!(
        newest.body,
        json!({ "version": "0.2.0", "file_name": "romevi-guard-windows.zip", "size": 5,
            "sha256": "ab".repeat(32), "url": file })
    );
    assert_eq!(launcher.get(&file).await.status, StatusCode::OK);

    // Only the launcher's token opens it, not the website's session.
    let mut nobody = Client::new(env, "10.0.15.3");
    for path in [PROGRAM, &file] {
        assert_eq!(nobody.get(path).await.status, StatusCode::UNAUTHORIZED);
        assert_eq!(browser.get(path).await.status, StatusCode::UNAUTHORIZED);
    }

    // No reader finds it among the downloads, a developer included.
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'guarded'")
        .execute(&env.state.db)
        .await
        .unwrap();
    for reader in [&mut nobody, &mut browser, &mut launcher] {
        let list = reader.get("/api/v1/downloads").await;
        assert_eq!((list.status, list.body), (StatusCode::OK, json!([])));
        let history = "/api/v1/downloads/history?product=guard&channel=release";
        assert_eq!(reader.get(history).await.body, json!([]));
        for id in &ids {
            for part in ["", "/file", "/manifest"] {
                let path = format!("/api/v1/downloads/{id}{part}");
                let status = reader.get(&path).await.status;
                assert_eq!(status, StatusCode::NOT_FOUND, "{path}");
            }
        }
    }
}
