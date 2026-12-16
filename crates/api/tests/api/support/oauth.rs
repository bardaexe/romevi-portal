// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

use super::*;

pub const LAUNCHER: &str = "romevi-launcher";

pub const CALLBACK: &str = "http://127.0.0.1:53682/callback";

/// The address the launcher opens in the browser, without the page's path.
pub fn authorize_query(challenge: &str, method: &str, redirect: &str, client: &str) -> String {
    url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs([
            ("response_type", "code"),
            ("client_id", client),
            ("redirect_uri", redirect),
            ("code_challenge", challenge),
            ("code_challenge_method", method),
            ("state", "state-0123456789"),
            ("scope", "launcher"),
        ])
        .finish()
}

pub fn query_of(url: &str) -> std::collections::HashMap<String, String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

/// Approves a launcher sign-in in `browser` with `challenge` and returns the code.
pub async fn approved_code(browser: &mut Client<'_>, challenge: &str) -> String {
    let query = authorize_query(challenge, "S256", CALLBACK, LAUNCHER);
    let asked = browser
        .get(&format!("/api/v1/oauth/authorize?{query}"))
        .await;
    assert_eq!(asked.body["status"], "ask", "{}", asked.body);
    assert_eq!(asked.body["client_name"], "ROME VI launcher");
    let mut answer: Value = query_of(&format!("http://x/?{query}"))
        .into_iter()
        .map(|(key, value)| (key, Value::String(value)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    answer["approve"] = true.into();
    let answer = browser.post("/api/v1/oauth/authorize", answer).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    let redirect = answer.body["redirect"].as_str().unwrap();
    assert!(redirect.starts_with(CALLBACK));
    let pairs = query_of(redirect);
    assert_eq!(pairs["state"], "state-0123456789");
    assert_eq!(pairs["iss"], "http://localhost:5173");
    pairs["code"].clone()
}

/// Signs `browser`'s account in to a launcher the way the launcher does (authorization code with
/// PKCE over loopback) and returns its access and refresh tokens.
pub async fn launcher_tokens(env: &Env, browser: &mut Client<'_>, ip: &str) -> (String, String) {
    let verifier = format!("v{}", "0123456789".repeat(5));
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(
        romevi_portal_api::platform::crypto::sha256(verifier.as_bytes()),
    );
    let code = approved_code(browser, &challenge).await;
    let mut launcher = Client::new(env, ip);
    let exchange = [
        ("grant_type", "authorization_code"),
        ("client_id", LAUNCHER),
        ("code", code.as_str()),
        ("redirect_uri", CALLBACK),
        ("code_verifier", verifier.as_str()),
        ("device", "Test PC"),
    ];
    let token = launcher.form("/api/v1/oauth/token", &exchange).await;
    assert_eq!(token.status, StatusCode::OK, "{}", token.body);
    assert_eq!(
        (
            token.body["token_type"].as_str(),
            token.body["expires_in"].as_i64(),
            token.body["scope"].as_str()
        ),
        (Some("Bearer"), Some(3600), Some("launcher"))
    );
    assert_eq!(token.headers.get("cache-control").unwrap(), "no-store");
    // A code works once.
    let again = launcher.form("/api/v1/oauth/token", &exchange).await;
    assert_eq!(
        (again.status, again.body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_grant"))
    );
    (
        token.body["access_token"].as_str().unwrap().to_owned(),
        token.body["refresh_token"].as_str().unwrap().to_owned(),
    )
}
