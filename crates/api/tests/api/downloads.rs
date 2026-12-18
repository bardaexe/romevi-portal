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
    // Upload links: a taken key or a bad name is refused; memory storage cannot sign one.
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
