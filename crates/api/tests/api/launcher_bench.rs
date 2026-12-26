// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

pub fn bench_fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/bench/valid")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub async fn launcher_and_bench(env: &Env) {
    let mut browser = verified(env, "10.0.9.1", "benchy", "benchy@example.com").await;

    // Clients find the endpoints at the standard address.
    let meta = browser.get("/.well-known/oauth-authorization-server").await;
    assert_eq!(meta.body["issuer"], "http://localhost:5173");
    assert_eq!(
        meta.body["token_endpoint"],
        "http://localhost:5173/api/v1/oauth/token"
    );
    assert_eq!(
        meta.body["code_challenge_methods_supported"],
        json!(["S256"])
    );

    // Unknown programs and non-loopback addresses are refused on the page, never redirected to.
    let challenge = "c".repeat(43);
    let response = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(
                &challenge,
                "S256",
                "https://evil.example/callback",
                LAUNCHER
            )
        ))
        .await;
    assert_eq!(
        (
            response.body["status"].as_str(),
            response.body["error"].as_str()
        ),
        (Some("refused"), Some("invalid_redirect_uri"))
    );
    let response = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(&challenge, "S256", CALLBACK, "someone-else")
        ))
        .await;
    assert_eq!(response.body["error"], "invalid_client");
    // Other mistakes go back to the program; PKCE is required.
    let response = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(&challenge, "plain", CALLBACK, LAUNCHER)
        ))
        .await;
    assert_eq!(response.body["status"], "redirect");
    let back = query_of(response.body["redirect"].as_str().unwrap());
    assert_eq!(
        (back["error"].as_str(), back["state"].as_str()),
        ("invalid_request", "state-0123456789")
    );
    // Declining tells the program so.
    let mut no: Value = query_of(&format!(
        "http://x/?{}",
        authorize_query(&challenge, "S256", CALLBACK, LAUNCHER)
    ))
    .into_iter()
    .map(|(key, value)| (key, Value::String(value)))
    .collect::<serde_json::Map<_, _>>()
    .into();
    no["approve"] = false.into();
    let response = browser.post("/api/v1/oauth/authorize", no).await;
    assert_eq!(
        query_of(response.body["redirect"].as_str().unwrap())["error"],
        "access_denied"
    );
    // Approving needs a signed-in browser.
    let mut anon = Client::new(env, "10.0.9.8");
    assert_eq!(
        anon.post("/api/v1/oauth/authorize", json!({ "approve": true }))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // A stolen code is useless without the verifier.
    let code = approved_code(&mut browser, &challenge).await;
    let mut stranger = Client::new(env, "10.0.9.9");
    let stolen = stranger
        .form(
            "/api/v1/oauth/token",
            &[
                ("grant_type", "authorization_code"),
                ("client_id", LAUNCHER),
                ("code", &code),
                ("redirect_uri", CALLBACK),
                ("code_verifier", &"x".repeat(43)),
            ],
        )
        .await;
    assert_eq!(stolen.body["error"], "invalid_grant");
    let response = stranger
        .form(
            "/api/v1/oauth/token",
            &[("grant_type", "authorization_code"), ("code", &code)],
        )
        .await;
    assert_eq!(
        (response.status, response.body["error"].as_str()),
        (StatusCode::UNAUTHORIZED, Some("invalid_client"))
    );

    let (token, refresh) = launcher_tokens(env, &mut browser, "10.0.9.1").await;
    let mut launcher = Client::new(env, "10.0.9.1");
    launcher.auth = Some(format!("Bearer {token}"));
    let me = launcher.get("/api/v1/launcher/me").await;
    assert_eq!(me.body["username"], "benchy");
    assert_eq!(me.body["trusted"], true);
    // The access token is not a browser session.
    assert_eq!(
        launcher.get("/api/v1/auth/me").await.body["user"],
        Value::Null
    );
    assert_eq!(
        launcher
            .call(Method::DELETE, "/api/v1/account", None)
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let signins = browser.get("/api/v1/account/launchers").await;
    assert_eq!(signins.body[0]["device"], "Test PC");
    // The first path stays, as an alias.
    let alias = browser.get("/api/v1/launcher/signins").await;
    assert_eq!(alias.body, signins.body);

    // The launcher reads the Downloads with its token, under the browser's rule: Dev is listed
    // and served only once the account has the developer role.
    env.state
        .storage
        .put(
            "releases/client/dev/windows/0.1.0/client.zip",
            b"dev client".to_vec(),
        )
        .await
        .unwrap();
    let mut tool = Client::new(env, "10.0.9.9");
    tool.auth = Some("Bearer release-token-for-tests".into());
    let dev = json!({ "product": "client", "channel": "dev", "platform": "windows", "version": "0.1.0", "file_name": "client.zip",
        "storage_key": "releases/client/dev/windows/0.1.0/client.zip", "size": 10, "sha256": "00".repeat(32),
        "source": "abc123+def456" });
    let dev = tool.post("/api/v1/releases", dev).await;
    assert_eq!(dev.status, StatusCode::CREATED, "{}", dev.body);
    let dev = dev.body["id"].as_str().unwrap().to_owned();
    // The release tooling lists every build of a product, Dev too, with what it was built from;
    // no one else can.
    let builds = tool.get("/api/v1/releases?product=client").await;
    assert_eq!(builds.status, StatusCode::OK, "{}", builds.body);
    assert_eq!(
        (
            builds.body[0]["channel"].as_str(),
            builds.body[0]["version"].as_str(),
            builds.body[0]["source"].as_str()
        ),
        (Some("dev"), Some("0.1.0"), Some("abc123+def456"))
    );
    assert_eq!(
        launcher.get("/api/v1/releases?product=client").await.status,
        StatusCode::UNAUTHORIZED
    );
    let odd = json!({ "product": "client", "channel": "dev", "platform": "windows", "version": "0.1.1", "file_name": "client.zip",
        "storage_key": "releases/client/dev/windows/0.1.0/client.zip", "size": 10, "sha256": "00".repeat(32),
        "source": "a b" });
    assert_eq!(
        tool.post("/api/v1/releases", odd).await.status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(launcher.get("/api/v1/downloads").await.body, json!([]));
    assert_eq!(
        launcher
            .get(&format!("/api/v1/downloads/{dev}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'benchy'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let listed = launcher.get("/api/v1/downloads").await;
    assert_eq!(
        (
            listed.body[0]["channel"].as_str(),
            listed.body[0]["product"].as_str()
        ),
        (Some("dev"), Some("client")),
        "{}",
        listed.body
    );
    assert_eq!(
        launcher
            .get(&format!("/api/v1/downloads/{dev}"))
            .await
            .status,
        StatusCode::OK
    );
    sqlx::query("UPDATE users SET roles = '{}' WHERE username = 'benchy'")
        .execute(&env.state.db)
        .await
        .unwrap();
    // A launcher token that is not (or no longer) live is refused rather than read as no one.
    let mut forged = Client::new(env, "10.0.9.7");
    forged.auth = Some(format!("Bearer romevi_at_{}", "0".repeat(43)));
    assert_eq!(
        forged.get("/api/v1/downloads").await.status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(anon.get("/api/v1/downloads").await.body, json!([]));

    // A join ticket for one game server, signed with a key from the published set.
    let server_key = "ab".repeat(32);
    let joined = launcher
        .post("/api/v1/launcher/join", json!({ "audience": server_key }))
        .await;
    assert_eq!(joined.status, StatusCode::OK, "{}", joined.body);
    assert_eq!(joined.body["expires_in"], 60);
    let ticket = joined.body["ticket"].as_str().unwrap();
    let parts: Vec<&str> = ticket.split('.').collect();
    let b64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    let claims: Value = serde_json::from_slice(&b64.decode(parts[1]).unwrap()).unwrap();
    assert_eq!(claims["aud"], server_key.as_str());
    // It says which account it is and nothing more about the player.
    assert!(claims["sub"].is_string());
    for personal in ["name", "nickname", "roles", "trusted", "picture"] {
        assert!(claims.get(personal).is_none(), "{personal}");
    }
    assert_eq!(claims["iss"], "http://localhost:5173");
    assert_eq!(
        claims["exp"].as_i64().unwrap() - claims["iat"].as_i64().unwrap(),
        60
    );
    let header: Value = serde_json::from_slice(&b64.decode(parts[0]).unwrap()).unwrap();
    let keys = anon.get("/api/v1/oauth/jwks").await;
    let jwk = keys.body["keys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|key| key["kid"] == header["kid"])
        .expect("the signing key is published");
    let public_x: [u8; 32] = b64
        .decode(jwk["x"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    let signature = ed25519_dalek::Signature::from_slice(&b64.decode(parts[2]).unwrap()).unwrap();
    ed25519_dalek::VerifyingKey::from_bytes(&public_x)
        .unwrap()
        .verify_strict(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
        .unwrap();
    assert_eq!(
        anon.post("/api/v1/launcher/join", json!({ "audience": server_key }))
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        launcher
            .post("/api/v1/launcher/join", json!({ "audience": "nope" }))
            .await
            .status,
        StatusCode::BAD_REQUEST
    );

    // A problem report from the launcher is a bug ticket the player follows on the portal.
    let report =
        json!({ "subject": "Install failed: Release", "body": "== Installing\nERROR: disk full" });
    assert_eq!(
        anon.post("/api/v1/launcher/reports", report.clone())
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
    let response = launcher.post("/api/v1/launcher/reports", report).await;
    assert_eq!(response.status, StatusCode::CREATED, "{}", response.body);
    let ticket = response.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        response.body["url"],
        format!("http://localhost:5173/support/{ticket}")
    );
    let ticket = browser
        .get(&format!("/api/v1/support/tickets/{ticket}"))
        .await;
    assert_eq!(
        (
            ticket.body["category"].as_str(),
            ticket.body["subject"].as_str()
        ),
        (Some("bug"), Some("Install failed: Release"))
    );
    assert_eq!(
        ticket.body["messages"][0]["body"],
        "== Installing\nERROR: disk full"
    );

    // The launcher reads the player's tickets and their messages with its token.
    let id = ticket.body["id"].as_str().unwrap().to_owned();
    let mine = launcher.get("/api/v1/launcher/support/tickets").await;
    assert_eq!(mine.status, StatusCode::OK, "{}", mine.body);
    assert_eq!(
        (mine.body[0]["id"].as_str(), mine.body[0]["status"].as_str()),
        (Some(id.as_str()), Some("open"))
    );
    let one = launcher
        .get(&format!("/api/v1/launcher/support/tickets/{id}"))
        .await;
    assert_eq!(one.body["messages"].as_array().unwrap().len(), 1);
    assert_eq!(
        launcher
            .get("/api/v1/launcher/support/tickets/00000000-0000-0000-0000-000000000000")
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    for path in [
        "/api/v1/launcher/support/tickets",
        "/api/v1/launcher/chat/conversations",
    ] {
        assert_eq!(anon.get(path).await.status, StatusCode::UNAUTHORIZED);
        assert_eq!(
            browser.get(path).await.status,
            StatusCode::UNAUTHORIZED,
            "the launcher's paths take no browser session"
        );
    }
    // Without Stream there are no conversations to read.
    let response = launcher.get("/api/v1/launcher/chat/conversations").await;
    assert_eq!(
        (response.status, response.code()),
        (StatusCode::SERVICE_UNAVAILABLE, "unavailable")
    );

    // Refreshing rotates the refresh token; the new access token works.
    let response = launcher
        .form(
            "/api/v1/oauth/token",
            &[
                ("grant_type", "refresh_token"),
                ("client_id", LAUNCHER),
                ("refresh_token", &refresh),
            ],
        )
        .await;
    assert_eq!(response.status, StatusCode::OK, "{}", response.body);
    let refresh = response.body["refresh_token"].as_str().unwrap().to_owned();
    launcher.auth = Some(format!(
        "Bearer {}",
        response.body["access_token"].as_str().unwrap()
    ));
    assert_eq!(
        launcher.get("/api/v1/launcher/me").await.status,
        StatusCode::OK
    );

    // A new account cannot share yet.
    let payload = bench_fixture("limits.json");
    let early = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!(
        (early.status, early.code()),
        (StatusCode::FORBIDDEN, "account-age")
    );
    sqlx::query("UPDATE users SET created_at = now() - interval '8 days'")
        .execute(&env.state.db)
        .await
        .unwrap();

    let ok = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.body);
    assert_eq!(ok.body["row"]["level"], "none");
    assert_eq!(ok.body["replaced"], false);
    // The same setup again replaces it.
    let again = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!(again.body["replaced"], true);

    let mut broken = payload.clone();
    broken["fps"]["bands"] = json!([90, 0, 0, 0, 0, 0]);
    assert_eq!(
        launcher.post("/api/v1/bench", broken).await.code(),
        "bands-sum"
    );
    let mut dev = payload.clone();
    dev["ch"] = "dev".into();
    assert_eq!(launcher.post("/api/v1/bench", dev).await.code(), "channel");
    // Without a launcher token nothing is taken, even with a browser session.
    assert_eq!(
        browser.post("/api/v1/bench", payload.clone()).await.status,
        StatusCode::UNAUTHORIZED
    );

    // Someone else's identical readings are refused.
    let mut other = verified(env, "10.0.9.2", "copycat", "copycat@example.com").await;
    sqlx::query("UPDATE users SET created_at = now() - interval '8 days'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let (other_token, _) = launcher_tokens(env, &mut other, "10.0.9.2").await;
    let mut copycat = Client::new(env, "10.0.9.2");
    copycat.auth = Some(format!("Bearer {other_token}"));
    assert_eq!(
        copycat.post("/api/v1/bench", payload.clone()).await.code(),
        "duplicate"
    );
    let mut own = payload.clone();
    own["fps"]["med"] = json!(own["fps"]["med"].as_f64().unwrap() + 0.1);
    let second = copycat.post("/api/v1/bench", own).await;
    assert_eq!(second.status, StatusCode::CREATED, "{}", second.body);
    assert_eq!(second.body["row"]["n"], 2);
    assert_eq!(second.body["row"]["level"], "early");

    // Everyone reads the aggregate; it has no account in it.
    let mut anyone = Client::new(env, "10.0.9.3");
    let agg = anyone.get("/api/v1/bench/aggregate").await;
    assert_eq!(agg.body["v"], 2);
    let build = &agg.body["channels"]["release"]["builds"][payload["b"].as_str().unwrap()];
    assert_eq!(build["version"], payload["bv"]);
    assert_eq!(build["buckets"][0]["n"], 2);
    assert!(!agg.body.to_string().contains("benchy"));
    let etag = agg
        .headers
        .get("etag")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let request = anyone
        .request(Method::GET, "/api/v1/bench/aggregate")
        .header("if-none-match", etag)
        .body(Body::empty())
        .unwrap();
    assert_eq!(anyone.send(request).await.status, StatusCode::NOT_MODIFIED);

    // A player removes what they shared; revoking the refresh token signs the launcher out.
    assert_eq!(
        launcher
            .get("/api/v1/bench/mine")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        launcher
            .call(Method::DELETE, "/api/v1/bench/mine", None)
            .await
            .body["removed"],
        1
    );
    assert_eq!(
        launcher
            .form(
                "/api/v1/oauth/revoke",
                &[("token", &refresh), ("client_id", LAUNCHER)]
            )
            .await
            .status,
        StatusCode::OK
    );
    assert_eq!(
        launcher.get("/api/v1/launcher/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    // A refresh token used twice was copied: the grant ends for everyone holding it.
    let (token, refresh) = launcher_tokens(env, &mut browser, "10.0.9.1").await;
    let mut fresh = Client::new(env, "10.0.9.1");
    let rotated = fresh
        .form(
            "/api/v1/oauth/token",
            &[
                ("grant_type", "refresh_token"),
                ("client_id", LAUNCHER),
                ("refresh_token", &refresh),
            ],
        )
        .await;
    fresh.auth = Some(format!(
        "Bearer {}",
        rotated.body["access_token"].as_str().unwrap()
    ));
    let replay = fresh
        .form(
            "/api/v1/oauth/token",
            &[
                ("grant_type", "refresh_token"),
                ("client_id", LAUNCHER),
                ("refresh_token", &refresh),
            ],
        )
        .await;
    assert_eq!(replay.body["error"], "invalid_grant");
    assert_eq!(
        fresh.get("/api/v1/launcher/me").await.status,
        StatusCode::UNAUTHORIZED
    );
    fresh.auth = Some(format!("Bearer {token}"));
    assert_eq!(
        fresh.get("/api/v1/launcher/me").await.status,
        StatusCode::UNAUTHORIZED
    );

    // Changing the password signs every launcher out.
    let response = other
        .post("/api/v1/account/password", json!({ "current_password": "a long enough password", "new_password": "another long password" }))
        .await;
    assert!(response.status.is_success(), "{}", response.body);
    assert_eq!(
        copycat.get("/api/v1/launcher/me").await.status,
        StatusCode::UNAUTHORIZED
    );
}
