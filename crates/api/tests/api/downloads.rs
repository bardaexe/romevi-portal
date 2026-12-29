// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub async fn downloads(env: &Env) {
    env.state
        .storage
        .put(
            "releases/launcher/release/1.0.0/ROME-VI-Setup.exe",
            b"binary".to_vec(),
        )
        .await
        .unwrap();
    env.state
        .storage
        .put("releases/build/dev/0.1.0/build.zip", b"dev build".to_vec())
        .await
        .unwrap();
    let mut tool = Client::new(env, "10.0.6.1");
    let release = |product: &str, channel: &str, version: &str, file: &str, key: &str| json!({ "product": product, "channel": channel, "version": version, "file_name": file, "storage_key": key, "size": 6, "sha256": "00".repeat(32) });
    let reply = tool
        .post(
            "/api/v1/releases",
            release(
                "launcher",
                "release",
                "1.0.0",
                "ROME-VI-Setup.exe",
                "releases/launcher/release/1.0.0/ROME-VI-Setup.exe",
            ),
        )
        .await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    tool.auth = Some("Bearer release-token-for-tests".into());
    let reply = tool
        .post(
            "/api/v1/releases",
            release(
                "launcher",
                "release",
                "1.0.0",
                "ROME-VI-Setup.exe",
                "releases/launcher/release/1.0.0/ROME-VI-Setup.exe",
            ),
        )
        .await;
    assert_eq!(reply.status, StatusCode::CREATED, "{}", reply.body);
    let launcher = reply.body["id"].as_str().unwrap().to_owned();
    tool.post(
        "/api/v1/releases",
        release(
            "build",
            "dev",
            "0.1.0",
            "build.zip",
            "releases/build/dev/0.1.0/build.zip",
        ),
    )
    .await;
    let reply = tool
        .post(
            "/api/v1/releases",
            release("build", "release", "0.1.0", "x.zip", "releases/missing"),
        )
        .await;
    assert_eq!(reply.code(), "missing_file");
    // Only a release's own file can become a download.
    env.state
        .storage
        .put("private/kept.bin", b"kept".to_vec())
        .await
        .unwrap();
    for key in ["private/kept.bin", "releases/../private/kept.bin"] {
        let reply = tool
            .post(
                "/api/v1/releases",
                release("build", "release", "0.1.0", "x.zip", key),
            )
            .await;
        assert_eq!(reply.code(), "invalid_release", "{key}");
    }
    // Only Release and Dev are channels: the retired Alpha and Beta are refused.
    for retired in ["alpha", "beta"] {
        let reply = tool
            .post(
                "/api/v1/releases",
                release("build", retired, "0.1.0", "x.zip", "releases/missing"),
            )
            .await;
        assert_eq!(reply.code(), "invalid_release");
    }
    // The dedicated server, one file per system; the same version may exist for each.
    env.state
        .storage
        .put(
            "releases/server/release/0.2.0/server-linux.zip",
            b"linux".to_vec(),
        )
        .await
        .unwrap();
    env.state
        .storage
        .put(
            "releases/server/release/0.2.0/server-windows.zip",
            b"windows".to_vec(),
        )
        .await
        .unwrap();
    for (platform, file) in [
        ("linux", "server-linux.zip"),
        ("windows", "server-windows.zip"),
    ] {
        let mut body = release(
            "server",
            "release",
            "0.2.0",
            file,
            &format!("releases/server/release/0.2.0/{file}"),
        );
        body["platform"] = platform.into();
        let response = tool.post("/api/v1/releases", body).await;
        assert_eq!(
            (response.status, response.body["platform"].as_str()),
            (StatusCode::CREATED, Some(platform)),
            "{}",
            response.body
        );
        // Notes can be written afterwards.
        let path = format!("/api/v1/releases/{}", response.body["id"].as_str().unwrap());
        let edited = tool
            .call(
                Method::PATCH,
                &path,
                Some(json!({ "notes": "- Fixed things." })),
            )
            .await;
        assert_eq!(edited.body["notes"], "- Fixed things.", "{}", edited.body);
    }
    let mut again = release(
        "server",
        "release",
        "0.2.0",
        "server-linux.zip",
        "releases/server/release/0.2.0/server-linux.zip",
    );
    again["platform"] = "linux".into();
    assert_eq!(
        tool.post("/api/v1/releases", again).await.code(),
        "release_exists"
    );
    let mut wrong = release(
        "server",
        "release",
        "0.3.0",
        "x.zip",
        "releases/server/release/0.2.0/server-linux.zip",
    );
    wrong["platform"] = "amiga".into();
    assert_eq!(
        tool.post("/api/v1/releases", wrong).await.code(),
        "invalid_release"
    );
    // Upload links: a registered version or a bad name is refused; a file a failed publish left
    // behind is not; memory storage cannot sign one.
    let upload = |version: &str, file: &str| json!({ "product": "server", "channel": "release", "platform": "linux", "version": version, "file_name": file });
    env.state
        .storage
        .put(
            "releases/server/release/linux/0.2.0/server-linux.zip",
            b"linux".to_vec(),
        )
        .await
        .unwrap();
    assert_eq!(
        tool.post(
            "/api/v1/releases/uploads",
            upload("0.2.0", "server-linux.zip")
        )
        .await
        .code(),
        "release_exists"
    );
    env.state
        .storage
        .put(
            "releases/server/release/linux/0.4.0/server-linux.zip",
            b"left behind".to_vec(),
        )
        .await
        .unwrap();
    assert_eq!(
        tool.post(
            "/api/v1/releases/uploads",
            upload("0.4.0", "server-linux.zip")
        )
        .await
        .status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        tool.post("/api/v1/releases/uploads", upload("0.3.0", "../x.zip"))
            .await
            .code(),
        "invalid_release"
    );
    assert_eq!(
        tool.post("/api/v1/releases/uploads", upload("0.3.0", "x.zip"))
            .await
            .status,
        StatusCode::SERVICE_UNAVAILABLE
    );

    // The dev channel only shows to developers.
    let mut anyone = Client::new(env, "10.0.6.2");
    assert_eq!(
        anyone
            .get("/api/v1/downloads")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        3
    );
    let mut dev = verified(env, "10.0.6.3", "developer1", "dev@example.com").await;
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'developer1'")
        .execute(&env.state.db)
        .await
        .unwrap();
    assert_eq!(
        dev.get("/api/v1/downloads")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        4
    );
    downloads_by_license(env, &mut tool, &mut dev).await;

    let link = anyone.get(&format!("/api/v1/downloads/{launcher}")).await;
    let url = link.body["url"].as_str().unwrap().to_owned();
    let response = env
        .app
        .clone()
        .oneshot(
            anyone
                .request(Method::GET, &url)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        response
            .headers()
            .get("content-disposition")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("ROME-VI-Setup.exe")
    );
    assert_eq!(
        &response.into_body().collect().await.unwrap().to_bytes()[..],
        b"binary"
    );
}

/// A game server reads the downloads with its license key, as the account that owns it: Dev only
/// when that account has the developer role, and `?channel=dev` says so plainly otherwise.
async fn downloads_by_license<'a>(env: &'a Env, tool: &mut Client<'a>, developer: &mut Client<'a>) {
    env.state
        .storage
        .put(
            "releases/server/dev/7/server-windows.zip",
            b"dev server".to_vec(),
        )
        .await
        .unwrap();
    let registered = tool
        .post(
            "/api/v1/releases",
            json!({ "product": "server", "channel": "dev", "platform": "windows", "version": "7", "file_name": "server-windows.zip", "storage_key": "releases/server/dev/7/server-windows.zip", "size": 10, "sha256": "00".repeat(32) }),
        )
        .await;
    assert_eq!(
        registered.status,
        StatusCode::CREATED,
        "{}",
        registered.body
    );
    let dev_server = registered.body["id"].as_str().unwrap().to_owned();
    let mut owner = verified(env, "10.0.6.4", "owner1", "owner@example.com").await;
    let mut plain = game_server(env, &mut owner, "203.0.113.31").await;
    let mut dev = game_server(env, developer, "203.0.113.32").await;

    // Not a developer's key: no Dev, and asking for it is refused with its own code.
    let everything = plain.get("/api/v1/downloads").await;
    assert_eq!(everything.status, StatusCode::OK, "{}", everything.body);
    let rows = everything.body.as_array().unwrap();
    assert!(
        rows.iter().all(|row| row["channel"] == "release"),
        "{rows:?}"
    );
    let refused = plain.get("/api/v1/downloads?channel=dev").await;
    assert_eq!(
        (refused.status, refused.code()),
        (StatusCode::FORBIDDEN, "developer_only")
    );
    assert!(
        refused.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("license key")
    );
    assert_eq!(
        plain
            .get(&format!("/api/v1/downloads/{dev_server}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let release = plain.get("/api/v1/downloads?channel=release").await.body;
    assert!(!release.as_array().unwrap().is_empty());
    assert!(
        release
            .as_array()
            .unwrap()
            .iter()
            .all(|row| row["channel"] == "release")
    );
    assert_eq!(
        plain.get("/api/v1/downloads?channel=alpha").await.code(),
        "invalid_channel"
    );

    // A developer's key: Dev is listed, and its file's link is given.
    let dev_rows = dev.get("/api/v1/downloads?channel=dev").await;
    assert_eq!(dev_rows.status, StatusCode::OK, "{}", dev_rows.body);
    let dev_rows = dev_rows.body.as_array().unwrap().clone();
    assert!(dev_rows.iter().all(|row| row["channel"] == "dev"));
    assert!(
        dev_rows
            .iter()
            .any(|row| row["product"] == "server" && row["version"] == "7")
    );
    let link = dev.get(&format!("/api/v1/downloads/{dev_server}")).await;
    assert_eq!(link.status, StatusCode::OK, "{}", link.body);
    let file = dev.get(link.body["url"].as_str().unwrap()).await;
    assert_eq!(file.status, StatusCode::OK);

    // The developer role taken away: the same key no longer sees Dev.
    sqlx::query("UPDATE users SET roles = '{}' WHERE username = 'developer1'")
        .execute(&env.state.db)
        .await
        .unwrap();
    assert_eq!(
        dev.get("/api/v1/downloads?channel=dev").await.code(),
        "developer_only"
    );
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'developer1'")
        .execute(&env.state.db)
        .await
        .unwrap();

    // A made-up key is refused as on the game API; no key at all is anyone.
    let mut unknown = Client::new(env, "203.0.113.33");
    unknown.auth = Some("License romevi_sk_madeupkeyfortests".into());
    let reply = unknown.get("/api/v1/downloads?channel=dev").await;
    assert_eq!(
        (reply.status, reply.code()),
        (StatusCode::UNAUTHORIZED, "license_invalid")
    );
    let mut nobody = Client::new(env, "203.0.113.34");
    assert_eq!(
        nobody.get("/api/v1/downloads?channel=dev").await.code(),
        "developer_only"
    );
}

/// A new server of `owner`'s, as its game server: a client at `ip` that sends its license key.
async fn game_server<'a>(env: &'a Env, owner: &mut Client<'a>, ip: &str) -> Client<'a> {
    let created = owner
        .post("/api/v1/servers", json!({ "name": "Updates" }))
        .await;
    assert_eq!(created.status, StatusCode::CREATED, "{}", created.body);
    let mut game = Client::new(env, ip);
    game.auth = Some(format!(
        "License {}",
        created.body["license_key"].as_str().unwrap()
    ));
    game
}
