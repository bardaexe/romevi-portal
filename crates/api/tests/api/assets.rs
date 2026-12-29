// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in files {
        writer
            .start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        writer.write_all(body.as_bytes()).unwrap();
    }
    writer.finish().unwrap().into_inner()
}

/// Gives the account the developer role.
pub async fn grant_developer(env: &Env, username: &str) {
    sqlx::query("UPDATE users SET roles = array_append(roles, 'developer') WHERE username = $1")
        .bind(username)
        .execute(&env.state.db)
        .await
        .unwrap();
}

pub async fn assets_reach_only_their_servers(env: &Env) {
    let mut owner = verified(env, "10.0.4.1", "scripter", "scripter@example.com").await;
    // Hosted assets are for developers for now: anyone else gets 404, as for an unknown route.
    assert_eq!(
        owner.get("/api/v1/assets").await.status,
        StatusCode::NOT_FOUND
    );
    let response = owner
        .post(
            "/api/v1/assets",
            json!({ "name": "nope", "description": "" }),
        )
        .await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::NOT_FOUND, "not_found")
    );
    let anyone = Client::new(env, "10.0.4.9").get("/api/v1/assets").await;
    assert_eq!(anyone.status, StatusCode::NOT_FOUND);
    grant_developer(env, "scripter").await;
    let server = owner
        .post("/api/v1/servers", json!({ "name": "Mine" }))
        .await;
    let key = server.body["license_key"].as_str().unwrap().to_owned();
    let server_id = server.body["server"]["id"].as_str().unwrap().to_owned();
    let asset = owner
        .post(
            "/api/v1/assets",
            json!({ "name": "bank-heist", "description": "Heists" }),
        )
        .await;
    assert_eq!(asset.status, StatusCode::CREATED, "{}", asset.body);
    let asset_id = asset.body["id"].as_str().unwrap().to_owned();

    let package = zip_of(&[
        (
            "bank-heist/manifest.lua",
            "fx_version 'cerulean'\nserver_script 'server.lua'\n",
        ),
        (
            "bank-heist/server.lua",
            "local vaultCode = 'top secret 4471' print(vaultCode)",
        ),
    ]);
    let boundary = "romeviboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"bank.zip\"\r\nContent-Type: application/zip\r\n\r\n"
    )
    .into_bytes();
    body.extend(&package);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let up = owner.send(request).await;
    assert_eq!(up.status, StatusCode::CREATED, "{}", up.body);
    assert_eq!(up.body["version"], 1);
    let version_id = up.body["version_id"].as_str().unwrap().to_owned();

    // Not assigned yet: the server gets nothing.
    let mut game = Client::new(env, "198.51.100.4");
    game.auth = Some(format!("License {key}"));
    let instance = uuid::Uuid::new_v4();
    game.post(
        "/api/v1/game/session",
        json!({ "instance_id": instance, "port": 30120, "key": "abababababababababababababababababababababababababababababababab" }),
    )
    .await;
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body, json!([]));

    let reply = owner
        .call(
            Method::PUT,
            &format!("/api/v1/assets/{asset_id}/servers"),
            Some(json!({ "server_ids": [server_id] })),
        )
        .await;
    assert_eq!(reply.status, StatusCode::OK, "{}", reply.body);
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body[0]["version_id"], version_id.as_str());

    // The package, as uploaded, matching the listed SHA-256.
    let response = env
        .app
        .clone()
        .oneshot(
            game.request(
                Method::GET,
                &format!("/api/v1/game/assets/{version_id}/package"),
            )
            .header("x-romevi-instance", instance.to_string())
            .body(Body::empty())
            .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let package = response.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(
        hex::encode(romevi_portal_api::platform::crypto::sha256(&package)),
        list.body[0]["sha256"].as_str().unwrap()
    );
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(package.to_vec())).unwrap();
    let mut server_lua = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("server.lua").unwrap(), &mut server_lua)
        .unwrap();
    assert_eq!(
        server_lua,
        "local vaultCode = 'top secret 4471' print(vaultCode)"
    );

    // Another user's license gets none of it, even knowing the version id.
    let mut other = verified(env, "10.0.4.2", "otherdev", "otherdev@example.com").await;
    grant_developer(env, "otherdev").await;
    let other_key = other
        .post("/api/v1/servers", json!({ "name": "Theirs" }))
        .await
        .body["license_key"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut thief = Client::new(env, "198.51.100.5");
    thief.auth = Some(format!("License {other_key}"));
    let thief_instance = uuid::Uuid::new_v4();
    thief
        .post(
            "/api/v1/game/session",
            json!({ "instance_id": thief_instance, "port": 30120, "key": "abababababababababababababababababababababababababababababababab" }),
        )
        .await;
    let response = thief
        .send(
            thief
                .request(
                    Method::GET,
                    &format!("/api/v1/game/assets/{version_id}/package"),
                )
                .header("x-romevi-instance", thief_instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
    // And they cannot assign servers they do not own.
    let response = other.post("/api/v1/assets", json!({ "name": "x" })).await;
    let theirs = response.body["id"].as_str().unwrap().to_owned();
    let response = other
        .call(
            Method::PUT,
            &format!("/api/v1/assets/{theirs}/servers"),
            Some(json!({ "server_ids": [server_id] })),
        )
        .await;
    assert_eq!(response.code(), "invalid_servers");

    let named = |label: &str, notes: &str, zip: &[u8]| {
        let mut body = format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"version\"\r\n\r\n{label}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"notes\"\r\n\r\n{notes}\r\n\
             --{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"v.zip\"\r\n\r\n"
        )
        .into_bytes();
        body.extend(zip);
        body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
        body
    };

    // A bad package is refused with the reason.
    let bad = zip_of(&[("manifest.lua", ""), ("../broken.lua", "print(1)")]);
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"b.zip\"\r\n\r\n"
    )
    .into_bytes();
    body.extend(&bad);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let response = owner.send(request).await;
    assert_eq!(response.code(), "invalid_package");
    assert!(
        response.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("broken.lua")
    );
    // So is one without a manifest, or with one that is not TOML.
    for (files, reason) in [
        (
            [("server.lua", ""), ("readme.txt", "")],
            "the zip needs a manifest.toml",
        ),
        (
            [("manifest.toml", "scripts {}"), ("server.lua", "")],
            "manifest.toml:1: this is not valid TOML",
        ),
    ] {
        let request = owner
            .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
            .header(
                "content-type",
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(Body::from(named("", "", &zip_of(&files))))
            .unwrap();
        let response = owner.send(request).await;
        assert_eq!(response.code(), "invalid_package");
        let message = response.body["error"]["message"].as_str().unwrap();
        assert!(message.starts_with(reason), "{message}");
    }

    // The owner updates the script: a named version with notes becomes what the server gets.
    let second_version = zip_of(&[
        ("bank-heist/manifest.toml", "scripts = [\"server.lua\"]\n"),
        ("bank-heist/server.lua", "print('v2')"),
    ]);
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(named("1.1.0", "Faster vault.", &second_version)))
        .unwrap();
    let up = owner.send(request).await;
    assert_eq!(
        (up.status, up.body["version"].as_i64()),
        (StatusCode::CREATED, Some(2)),
        "{}",
        up.body
    );
    let v2_id = up.body["version_id"].as_str().unwrap().to_owned();
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body[0]["version_id"], v2_id.as_str());
    let detail = owner.get(&format!("/api/v1/assets/{asset_id}")).await;
    assert_eq!(
        (
            detail.body["versions"][0]["label"].as_str(),
            detail.body["versions"][0]["notes"].as_str()
        ),
        (Some("1.1.0"), Some("Faster vault."))
    );
    // A version name is used once per asset.
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(named("1.1.0", "", &second_version)))
        .unwrap();
    assert_eq!(owner.send(request).await.code(), "version_exists");

    // Withdrawing a bad version sends servers back to the previous one; restoring undoes it.
    let path = format!("/api/v1/assets/{asset_id}/versions/{v2_id}");
    let response = owner
        .call(Method::PATCH, &path, Some(json!({ "withdrawn": true })))
        .await;
    assert_eq!(response.status, StatusCode::NO_CONTENT, "{}", response.body);
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body[0]["version_id"], version_id.as_str());
    assert_eq!(
        owner.get(&format!("/api/v1/assets/{asset_id}")).await.body["latest_version"],
        1
    );
    let gone = game
        .send(
            game.request(Method::GET, &format!("/api/v1/game/assets/{v2_id}/package"))
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND);
    assert_eq!(
        other
            .call(Method::PATCH, &path, Some(json!({ "withdrawn": false })))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    owner
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "withdrawn": false, "notes": "Faster vault, fixed." })),
        )
        .await;
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body[0]["version_id"], v2_id.as_str());

    // Once the owner is no developer, servers get none of their assets.
    sqlx::query("UPDATE users SET roles = '{}' WHERE username = 'scripter'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let list = game
        .send(
            game.request(Method::GET, "/api/v1/game/assets")
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(list.body, json!([]), "{}", list.body);
    let response = game
        .send(
            game.request(Method::GET, &format!("/api/v1/game/assets/{v2_id}/package"))
                .header("x-romevi-instance", instance.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(response.status, StatusCode::NOT_FOUND);
}
