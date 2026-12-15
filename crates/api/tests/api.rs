// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! End-to-end tests of the API against a real PostgreSQL (downloaded and started by
//! `postgresql_embedded`), one fresh database per scenario. Requests go through the full router
//! (middleware included) without a network socket.

#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use base64::Engine;
use http_body_util::BodyExt;
use postgresql_embedded::PostgreSQL;
use romevi_portal_api::config::Config;
use romevi_portal_api::mail::{Mail, Mailer};
use romevi_portal_api::state::AppState;
use serde_json::{Value, json};
use tower::ServiceExt;

struct Env {
    app: Router,
    state: AppState,
    mail: Arc<Mutex<Vec<Mail>>>,
}

async fn env(pg: &PostgreSQL, name: &str) -> Env {
    env_with(pg, name, None).await
}

/// What the portal asked Stream: method, path, body.
type StreamCalls = Arc<Mutex<Vec<(String, String, Value)>>>;

/// A stand-in for Stream Chat that records every call and agrees to all of them.
async fn fake_stream() -> (String, StreamCalls) {
    let calls: StreamCalls = Arc::default();
    let record = calls.clone();
    let app = Router::new().fallback(
        move |method: Method, uri: axum::http::Uri, body: axum::body::Bytes| {
            let record = record.clone();
            async move {
                let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
                assert!(
                    uri.query().unwrap_or("").contains("api_key=test-key"),
                    "{uri}"
                );
                record
                    .lock()
                    .unwrap()
                    .push((method.to_string(), uri.path().to_owned(), body));
                let answer = if uri.path().ends_with("/message") {
                    json!({ "message": { "id": "m1" } })
                } else {
                    json!({})
                };
                axum::Json(answer)
            }
        },
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    (format!("http://{address}"), calls)
}

fn stream_calls(calls: &StreamCalls, method: &str, path: &str) -> Vec<Value> {
    calls
        .lock()
        .unwrap()
        .iter()
        .filter(|(m, p, _)| m == method && p == path)
        .map(|(_, _, b)| b.clone())
        .collect()
}

async fn env_with(pg: &PostgreSQL, name: &str, stream: Option<String>) -> Env {
    env_adjusted(pg, name, stream, |_| {}).await
}

async fn env_adjusted(
    pg: &PostgreSQL,
    name: &str,
    stream: Option<String>,
    adjust: impl FnOnce(&mut Config),
) -> Env {
    pg.create_database(name).await.unwrap();
    let mut config = Config::for_tests(pg.settings().url(name));
    adjust(&mut config);
    config.client_ip_header = Some("x-real-ip".into());
    config.stream = stream.map(|base_url| romevi_portal_api::config::StreamConfig {
        api_key: "test-key".into(),
        api_secret: "test-secret".to_owned().into(),
        base_url,
    });
    let db = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let mail = Arc::new(Mutex::new(Vec::new()));
    let state = AppState::with(config, db, Mailer::Memory(mail.clone()))
        .await
        .unwrap();
    Env {
        app: romevi_portal_api::router(state.clone()),
        state,
        mail,
    }
}

/// One browser (or game server): its own address and cookie jar.
struct Client<'a> {
    env: &'a Env,
    ip: String,
    cookies: Vec<(String, String)>,
    auth: Option<String>,
}

struct Answer {
    status: StatusCode,
    body: Value,
    headers: HeaderMap,
}

impl Answer {
    fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }
}

impl<'a> Client<'a> {
    fn new(env: &'a Env, ip: &str) -> Self {
        Self {
            env,
            ip: ip.into(),
            cookies: Vec::new(),
            auth: None,
        }
    }

    async fn send(&mut self, request: Request<Body>) -> Answer {
        let response = self.env.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        for cookie in headers.get_all("set-cookie") {
            let text = cookie.to_str().unwrap();
            let (pair, _) = text.split_once(';').unwrap_or((text, ""));
            let (k, v) = pair.split_once('=').unwrap();
            self.cookies.retain(|(name, _)| name != k);
            if !v.is_empty() && !text.contains("Max-Age=0") {
                self.cookies.push((k.into(), v.into()));
            }
        }
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Answer {
            status,
            body,
            headers,
        }
    }

    fn request(&self, method: Method, path: &str) -> axum::http::request::Builder {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header("x-real-ip", &self.ip)
            .header("x-romevi-csrf", "1");
        if !self.cookies.is_empty() {
            let jar: Vec<String> = self
                .cookies
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect();
            b = b.header("cookie", jar.join("; "));
        }
        if let Some(auth) = &self.auth {
            b = b.header("authorization", auth);
        }
        b
    }

    async fn call(&mut self, method: Method, path: &str, body: Option<Value>) -> Answer {
        let b = self.request(method, path);
        let request = match body {
            Some(v) => b
                .header("content-type", "application/json")
                .body(Body::from(v.to_string()))
                .unwrap(),
            None => b.body(Body::empty()).unwrap(),
        };
        self.send(request).await
    }

    async fn get(&mut self, path: &str) -> Answer {
        self.call(Method::GET, path, None).await
    }

    async fn post(&mut self, path: &str, body: Value) -> Answer {
        self.call(Method::POST, path, Some(body)).await
    }

    /// A form-encoded POST, as OAuth clients send to the token and revocation endpoints.
    async fn form(&mut self, path: &str, pairs: &[(&str, &str)]) -> Answer {
        let body = url::form_urlencoded::Serializer::new(String::new())
            .extend_pairs(pairs)
            .finish();
        let request = Request::builder()
            .method(Method::POST)
            .uri(path)
            .header("x-real-ip", &self.ip)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap();
        self.send(request).await
    }
}

fn last_link(env: &Env, to: &str) -> String {
    let mail = env.mail.lock().unwrap();
    let m = mail
        .iter()
        .rev()
        .find(|m| m.to == to)
        .expect("an email was sent");
    let start = m.body.find("token=").unwrap() + "token=".len();
    m.body[start..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

async fn register<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut c = Client::new(env, ip);
    let a = c
        .post(
            "/api/v1/auth/register",
            json!({ "username": username, "email": email, "nickname": username, "password": "a long enough password", "adult": true }),
        )
        .await;
    assert_eq!(a.status, StatusCode::CREATED, "{}", a.body);
    c
}

async fn verified<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut c = register(env, ip, username, email).await;
    let token = last_link(env, email);
    let a = c
        .post("/api/v1/auth/email/verify", json!({ "token": token }))
        .await;
    assert_eq!(a.status, StatusCode::NO_CONTENT, "{}", a.body);
    c
}

#[tokio::test(flavor = "multi_thread")]
async fn api() {
    let settings = postgresql_embedded::Settings {
        timeout: Some(std::time::Duration::from_secs(300)),
        ..Default::default()
    };
    let mut pg = PostgreSQL::new(settings);
    pg.setup().await.unwrap();
    pg.start().await.unwrap();
    // The docs the MCP server and the catalog search answer from, read from the checkout
    // (served, they come from the docs site).
    let dir = docs_checkout();
    tokio::task::spawn_blocking(move || romevi_portal_api::mcp::docs::load_dir(&dir))
        .await
        .unwrap()
        .expect("romevi-docs checked out beside romevi-portal, or PORTAL_DOCS_DIR");

    accounts(&env(&pg, "accounts").await).await;
    email_and_password_reset(&env(&pg, "reset").await).await;
    cross_site_requests_are_refused(&env(&pg, "csrf").await).await;
    docs_mcp_is_public(&env(&pg, "mcp").await).await;
    catalog_search(&env(&pg, "catalog").await).await;
    servers_and_licenses(&env(&pg, "servers").await).await;
    probe_claims(&pg).await;
    server_keys(&env(&pg, "keys").await).await;
    assets_reach_only_their_servers(&env(&pg, "assets").await).await;
    support_and_admin(&env(&pg, "support").await).await;
    downloads(&env(&pg, "downloads").await).await;
    launcher_and_bench(&env(&pg, "bench").await).await;
    avatars(&env(&pg, "avatars").await).await;
    server_pages(&env(&pg, "pages").await).await;
    friends_and_reports(&env(&pg, "friends").await).await;
    telemetry(&env(&pg, "telemetry").await).await;
    profile_sharing(&env(&pg, "profile_sharing").await).await;
    telemetry_unreachable(&env(&pg, "telemetry_down").await).await;
    telemetry_disabled(&env_adjusted(&pg, "telemetry_off", None, |c| c.telemetry = None).await)
        .await;
    let (stream, calls) = fake_stream().await;
    profiles_and_messages(&env_with(&pg, "messages", Some(stream)).await, &calls).await;

    pg.stop().await.unwrap();
}

async fn accounts(env: &Env) {
    let mut a = register(env, "10.0.0.1", "dorb1201", "first@example.com").await;
    let me = a.get("/api/v1/auth/me").await;
    assert_eq!(me.body["user"]["username"], "dorb1201");
    assert_eq!(me.body["user"]["email_verified_at"], Value::Null);

    // Username and email are each unique on their own, case-insensitively.
    let mut b = Client::new(env, "10.0.0.2");
    let body = |u: &str, e: &str| json!({ "username": u, "email": e, "nickname": "x", "password": "a long enough password", "adult": true });
    let r = b
        .post(
            "/api/v1/auth/register",
            body("DORB1201", "other@example.com"),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::CONFLICT, "username_taken")
    );
    let r = b
        .post(
            "/api/v1/auth/register",
            body("someone_else", "FIRST@example.com"),
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "email_taken"));

    // The availability check (bloom filter, confirmed in the database).
    let r = b
        .get("/api/v1/auth/availability?username=Dorb1201&email=first@example.com")
        .await;
    assert_eq!(r.body, json!({ "username": false, "email": false }));
    let r = b
        .get("/api/v1/auth/availability?username=free_name&email=free@example.com")
        .await;
    assert_eq!(r.body, json!({ "username": true, "email": true }));

    // Sign out, then in with the username or the email; wrong passwords are refused.
    assert_eq!(
        a.post("/api/v1/auth/logout", json!({})).await.status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "dorb1201", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "nobody", "password": "wrong password!" }),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let r = a
        .post(
            "/api/v1/auth/login",
            json!({ "login": "First@Example.com", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        a.get("/api/v1/auth/me").await.body["user"]["username"],
        "dorb1201"
    );

    // Sessions: list, and the cookie is HttpOnly + Secure + __Host-.
    let s = a.get("/api/v1/account/sessions").await;
    assert_eq!(
        s.body
            .as_array()
            .unwrap()
            .iter()
            .filter(|x| x["current"] == true)
            .count(),
        1
    );
    let cookie = r.headers.get("set-cookie").unwrap().to_str().unwrap();
    assert!(
        cookie.starts_with("__Host-romevi_session=")
            && cookie.contains("HttpOnly")
            && cookie.contains("Secure")
    );

    // Weak passwords and bad names are refused.
    let r = b.post("/api/v1/auth/register", json!({ "username": "ab", "email": "x@example.com", "nickname": "x", "password": "a long enough password", "adult": true })).await;
    assert_eq!(r.code(), "invalid_username");
    let r = b.post("/api/v1/auth/register", json!({ "username": "newuser", "email": "x@example.com", "nickname": "x", "password": "short", "adult": true })).await;
    assert_eq!(r.code(), "weak_password");

    // Adults only: sign-up needs "I am 18 or older", and nothing is created without it.
    let mut c = Client::new(env, "10.0.0.3");
    let person = json!({ "username": "grown_up", "email": "grown@example.com", "nickname": "Grown", "password": "a long enough password" });
    for adult in [None, Some(json!(false))] {
        let mut attempt = person.clone();
        if let Some(adult) = adult {
            attempt["adult"] = adult;
        }
        let r = c.post("/api/v1/auth/register", attempt).await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "age_not_confirmed"),
            "{}",
            r.body
        );
        assert!(r.body["error"]["message"].as_str().unwrap().contains("18"));
    }
    assert_eq!(c.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let none: Option<(uuid::Uuid,)> =
        sqlx::query_as("SELECT id FROM users WHERE username = 'grown_up'")
            .fetch_optional(&env.state.db)
            .await
            .unwrap();
    assert!(none.is_none());
    let mut attempt = person.clone();
    attempt["adult"] = json!(true);
    let r = c.post("/api/v1/auth/register", attempt).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(
        c.get("/api/v1/auth/me").await.body["user"]["username"],
        "grown_up"
    );
    // When it was confirmed is kept; accounts from before the question keep null and still sign in.
    let (confirmed,): (bool,) = sqlx::query_as(
        "SELECT adult_confirmed_at BETWEEN now() - interval '1 minute' AND now() FROM users WHERE username = 'grown_up'",
    )
    .fetch_one(&env.state.db)
    .await
    .unwrap();
    assert!(confirmed);
    sqlx::query("UPDATE users SET adult_confirmed_at = NULL WHERE username = 'grown_up'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let mut d = Client::new(env, "10.0.0.4");
    let r = d
        .post(
            "/api/v1/auth/login",
            json!({ "login": "grown_up", "password": "a long enough password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

async fn email_and_password_reset(env: &Env) {
    let mut a = register(env, "10.0.1.1", "resetme", "reset@example.com").await;
    let token = last_link(env, "reset@example.com");
    assert_eq!(
        a.post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    // Single use.
    assert_eq!(
        a.post("/api/v1/auth/email/verify", json!({ "token": token }))
            .await
            .code(),
        "invalid_token"
    );
    assert!(a.get("/api/v1/auth/me").await.body["user"]["email_verified_at"].is_string());

    let mut other = Client::new(env, "10.0.1.2");
    // Unknown addresses look the same as known ones.
    assert_eq!(
        other
            .post(
                "/api/v1/auth/password/forgot",
                json!({ "email": "nobody@example.com" })
            )
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        other
            .post(
                "/api/v1/auth/password/forgot",
                json!({ "email": "reset@example.com" })
            )
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let token = last_link(env, "reset@example.com");
    let r = other
        .post(
            "/api/v1/auth/password/reset",
            json!({ "token": token, "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    // Every session ended.
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = other
        .post(
            "/api/v1/auth/login",
            json!({ "login": "resetme", "password": "a brand new password" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
}

async fn cross_site_requests_are_refused(env: &Env) {
    let mut c = Client::new(env, "10.0.2.1");
    let body = json!({ "login": "x", "password": "y" }).to_string();
    let no_header = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/login")
        .header("x-real-ip", "10.0.2.1")
        .header("content-type", "application/json")
        .body(Body::from(body.clone()))
        .unwrap();
    assert_eq!(c.send(no_header).await.status, StatusCode::FORBIDDEN);
    let other_origin = c
        .request(Method::POST, "/api/v1/auth/login")
        .header("origin", "https://evil.example")
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    assert_eq!(c.send(other_origin).await.status, StatusCode::FORBIDDEN);
    let r = c.get("/api/v1/nothing-here").await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    assert_eq!(r.headers.get("x-content-type-options").unwrap(), "nosniff");
    assert_eq!(r.headers.get("cache-control").unwrap(), "no-store");
}

/// The docs' MCP server: no sign-in, no CSRF header, from any site, and limited by address.
async fn docs_mcp_is_public(env: &Env) {
    let post = |ip: &str, body: Value| {
        Request::builder()
            .method(Method::POST)
            .uri("/mcp")
            .header("host", "api.romevi.net")
            .header("x-real-ip", ip)
            .header("origin", "https://elsewhere.example")
            .header("content-type", "application/json")
            .header("accept", "application/json, text/event-stream")
            .body(Body::from(body.to_string()))
            .unwrap()
    };
    let initialize = json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": { "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } }
    });
    let mut client = Client::new(env, "10.9.0.1");
    let answer = client.send(post("10.9.0.1", initialize.clone())).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
    assert_eq!(answer.body["result"]["serverInfo"]["name"], "romevi-docs");

    // Its own limit: a burst, then refusals for that address only.
    let mut limited = false;
    for _ in 0..80 {
        if client
            .send(post("10.9.0.2", initialize.clone()))
            .await
            .status
            == StatusCode::TOO_MANY_REQUESTS
        {
            limited = true;
            break;
        }
    }
    assert!(limited, "the MCP limit applies");
    let answer = client.send(post("10.9.0.3", initialize)).await;
    assert_eq!(answer.status, StatusCode::OK);
}

/// The romevi-docs checkout the API's docs are read from in the tests: `PORTAL_DOCS_DIR`, else
/// the one beside romevi-portal.
fn docs_checkout() -> std::path::PathBuf {
    std::env::var_os("PORTAL_DOCS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../romevi-docs").into())
}

/// The checkout's catalog, for the catalog's expectations.
fn content_catalog() -> Value {
    let path = docs_checkout().join("content/catalog/catalog.json");
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e} (romevi-docs checked out?)", path.display()));
    serde_json::from_str(&text).unwrap()
}

async fn catalog_search(env: &Env) {
    let data = content_catalog();
    let mut c = Client::new(env, "10.8.0.1");
    let peds = data["peds"].as_array().unwrap();

    // Without a query: the kind in its own order, the same rows as the site's page files.
    let first = c.get("/api/v1/catalog/peds").await;
    assert_eq!(first.status, StatusCode::OK, "{}", first.body);
    assert_eq!(first.body["kind"], "peds");
    assert_eq!(first.body["total"], peds.len());
    assert_eq!(first.body["size"], 60);
    assert_eq!(first.body["page"], 1);
    assert_eq!(first.body["pages"], peds.len().div_ceil(60));
    let row = |e: &Value| {
        let mut out = serde_json::Map::new();
        for k in [
            "name",
            "hash",
            "joaat",
            "display_name",
            "class",
            "character",
            "image",
        ] {
            if let Some(v) = e.get(k).filter(|v| k == "name" || !v.is_null()) {
                out.insert(k.to_owned(), v.clone());
            }
        }
        Value::Object(out)
    };
    assert_eq!(first.body["items"][0], row(&peds[0]));
    assert_eq!(first.body["items"].as_array().unwrap().len(), 60);
    assert!(first.body["items"][0].get("stats").is_none());
    // Cached for an hour, and unchanged until the docs site publishes other docs.
    assert_eq!(first.headers["cache-control"], "public, max-age=3600");
    // Readable from the docs site's pages, another origin.
    assert_eq!(first.headers["access-control-allow-origin"], "*");
    assert_eq!(
        first.headers["cross-origin-resource-policy"],
        "cross-origin"
    );
    let etag = first.headers["etag"].to_str().unwrap().to_owned();
    let again = c
        .send(
            c.request(Method::GET, "/api/v1/catalog/peds?page=2")
                .header("if-none-match", &etag)
                .body(Body::empty())
                .unwrap(),
        )
        .await;
    assert_eq!(again.status, StatusCode::NOT_MODIFIED);
    assert_eq!(again.headers["etag"], etag.as_str());
    assert_eq!(again.headers["access-control-allow-origin"], "*");
    assert_eq!(
        again.headers["cross-origin-resource-policy"],
        "cross-origin"
    );

    // A middle page, the last page, past the end.
    let pages = peds.len().div_ceil(60);
    let middle = c.get("/api/v1/catalog/peds?page=2").await;
    assert_eq!(middle.body["items"][0], row(&peds[60]));
    let last = c.get(&format!("/api/v1/catalog/peds?page={pages}")).await;
    assert_eq!(
        last.body["items"].as_array().unwrap().len(),
        peds.len() - (pages - 1) * 60
    );
    let past = c
        .get(&format!("/api/v1/catalog/peds?page={}", pages + 1))
        .await;
    assert_eq!(past.status, StatusCode::OK);
    assert_eq!(past.body["items"], json!([]));
    assert_eq!(past.body["pages"], pages);
    let small = c.get("/api/v1/catalog/peds?size=7&page=3").await;
    assert_eq!(small.body["items"][0], row(&peds[14]));
    assert_eq!(small.body["pages"], peds.len().div_ceil(7));

    // A query of any length, over everything: one letter, a name, a display name, both hashes.
    let one = c.get("/api/v1/catalog/peds?q=a").await;
    assert!(one.body["total"].as_u64().unwrap() > 60);
    let empty = c.get("/api/v1/catalog/peds?q=").await;
    assert_eq!(empty.body["total"], peds.len());
    let named = peds.iter().find(|p| p["name"].is_string()).unwrap();
    let name = named["name"].as_str().unwrap();
    let by_name = c.get(&format!("/api/v1/catalog/peds?q={name}")).await;
    assert_eq!(by_name.body["items"][0]["name"], name);
    for hash in [
        named["hash"].as_str().unwrap(),
        named["joaat"].as_str().unwrap(),
    ] {
        let by_hash = c
            .get(&format!("/api/v1/catalog/peds?q={}", hash.to_lowercase()))
            .await;
        assert_eq!(by_hash.body["items"][0]["name"], name, "{hash}");
    }
    let vehicles = data["vehicles"].as_array().unwrap();
    let shown = vehicles
        .iter()
        .find(|v| v["display_name"].is_string())
        .unwrap();
    let display = shown["display_name"].as_str().unwrap();
    let by_display = c
        .get(&format!(
            "/api/v1/catalog/vehicles?q={}",
            url::form_urlencoded::byte_serialize(display.as_bytes()).collect::<String>()
        ))
        .await;
    assert!(
        by_display.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["display_name"] == display),
        "{display}"
    );

    // Filters: a class, pictures.
    let class = peds[0]["class"].as_str().unwrap();
    let in_class = c
        .get(&format!(
            "/api/v1/catalog/peds?class={}",
            url::form_urlencoded::byte_serialize(class.as_bytes()).collect::<String>()
        ))
        .await;
    let count = peds.iter().filter(|p| p["class"] == class).count();
    assert_eq!(in_class.body["total"], count);
    let pictured = c.get("/api/v1/catalog/peds?pictures=1&size=100").await;
    let with = peds.iter().filter(|p| p["image"].is_string()).count();
    assert_eq!(pictured.body["total"], with);
    assert!(
        pictured.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .all(|p| p["image"].is_string())
    );

    // Objects: names, by one letter, by part of a name, by key; 100 a page.
    let mut o = Client::new(env, "10.8.0.2");
    let objects = o.get("/api/v1/catalog/objects").await;
    if objects.status == StatusCode::OK {
        assert_eq!(objects.body["size"], 100);
        let name = objects.body["items"][0].as_str().unwrap().to_owned();
        let letter = o.get("/api/v1/catalog/objects?q=z&page=2").await;
        assert!(letter.body["total"].as_u64().unwrap() > 100);
        assert!(
            letter.body["items"]
                .as_array()
                .unwrap()
                .iter()
                .all(|n| n.as_str().unwrap().contains('z'))
        );
        let part = o.get("/api/v1/catalog/objects?q=chair").await;
        assert!(part.body["total"].as_u64().unwrap() > 0);
        let key = format!("0x{:016X}", romevi_portal_api::mcp::docs::model_key(&name));
        let by_key = o.get(&format!("/api/v1/catalog/objects?q={key}")).await;
        assert_eq!(by_key.body["items"], json!([name]));
        let hash = format!("0x{:08x}", romevi_portal_api::mcp::docs::joaat(&name));
        let by_hash = o.get(&format!("/api/v1/catalog/objects?q={hash}")).await;
        assert!(
            by_hash.body["items"]
                .as_array()
                .unwrap()
                .contains(&json!(name))
        );
    }

    // Bad parameters in the API's error shape, an unknown kind.
    let mut b = Client::new(env, "10.8.0.3");
    for bad in [
        "size=0",
        "size=101",
        "page=0",
        "page=x",
        "pictures=2",
        &format!("q={}", "a".repeat(65)),
    ] {
        let answer = b.get(&format!("/api/v1/catalog/peds?{bad}")).await;
        assert_eq!(answer.status, StatusCode::BAD_REQUEST, "{bad}");
        assert_eq!(answer.code(), "bad_parameter", "{bad}");
        assert_eq!(answer.headers["access-control-allow-origin"], "*", "{bad}");
    }
    assert_eq!(
        b.get("/api/v1/catalog/peds?size=100").await.status,
        StatusCode::OK
    );
    let unknown = b.get("/api/v1/catalog/boats").await;
    assert_eq!(unknown.status, StatusCode::NOT_FOUND);
    assert_eq!(unknown.code(), "not_found");
    assert_eq!(unknown.headers["access-control-allow-origin"], "*");
    assert_eq!(
        unknown.headers["cross-origin-resource-policy"],
        "cross-origin"
    );
    // Other routes stay closed to other origins.
    let elsewhere = b.get("/api/v1/nothing-here").await;
    assert!(
        elsewhere
            .headers
            .get("access-control-allow-origin")
            .is_none()
    );
    assert_eq!(
        elsewhere.headers["cross-origin-resource-policy"],
        "same-origin"
    );

    // Its own limit, by address: several page turns pass, a flood does not.
    let mut l = Client::new(env, "10.8.0.4");
    for _ in 0..30 {
        assert_eq!(
            l.get("/api/v1/catalog/weapons?q=a").await.status,
            StatusCode::OK
        );
    }
    let mut limited = false;
    for _ in 0..80 {
        let answer = l.get("/api/v1/catalog/weapons?q=a").await;
        if answer.status == StatusCode::TOO_MANY_REQUESTS {
            assert_eq!(answer.headers["access-control-allow-origin"], "*");
            limited = true;
            break;
        }
    }
    assert!(limited, "the catalog limit applies");
    assert_eq!(
        Client::new(env, "10.8.0.5")
            .get("/api/v1/catalog/weapons")
            .await
            .status,
        StatusCode::OK
    );
}

async fn servers_and_licenses(env: &Env) {
    let mut unverified = register(env, "10.0.3.1", "unverified", "unverified@example.com").await;
    let r = unverified
        .post("/api/v1/servers", json!({ "name": "Nope" }))
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let mut owner = verified(env, "10.0.3.2", "owner", "owner@example.com").await;
    let r = owner
        .post("/api/v1/servers", json!({ "name": "Leonida RP" }))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let key = r.body["license_key"].as_str().unwrap().to_owned();
    let server_id = r.body["server"]["id"].as_str().unwrap().to_owned();
    assert!(key.starts_with("romevi_sk_"));
    assert_eq!(r.body["server"]["online"], false);
    // The free plan allows one server.
    let r = owner
        .post("/api/v1/servers", json!({ "name": "Second" }))
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::PAYMENT_REQUIRED, "plan_limit")
    );

    // The game server starts a session; a second copy with the same key is refused.
    let mut game = Client::new(env, "203.0.113.7");
    game.auth = Some(format!("License {key}"));
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    let session = |id: uuid::Uuid| json!({ "instance_id": id, "port": 30120, "hostname": "Leonida RP", "game_mode": "roleplay", "version": "17", "key": "abababababababababababababababababababababababababababababababab",  "max_players": 500, "page": { "tags": ["RP", "economy"] } });
    let r = game.post("/api/v1/game/session", session(first)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["max_players"], 32, "capped by the free plan");
    // The owner is named, by the same id their join tickets carry, so the server makes them admin.
    let owner_id = owner.get("/api/v1/auth/me").await.body["user"]["id"].clone();
    assert!(owner_id.is_string());
    assert_eq!(r.body["owner_id"], owner_id);
    let r = game.post("/api/v1/game/session", session(second)).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::CONFLICT, "license_in_use")
    );
    // The same instance may start again (a restart of its own session).
    assert_eq!(
        game.post("/api/v1/game/session", session(first))
            .await
            .status,
        StatusCode::OK
    );

    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": first, "players": 12, "max_players": 32 }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": second, "players": 1 }),
        )
        .await;
    assert_eq!(r.code(), "lease_lost");

    // Online, but the portal could not reach it: not listed, and its owner sees why. (The tests'
    // game servers are at documentation addresses, which the portal never connects to.)
    let mut anyone = Client::new(env, "10.0.3.9");
    let mine = probed(&mut owner, &server_id).await;
    assert_eq!(
        (
            mine["online"].as_bool(),
            mine["reachable"].as_bool(),
            mine["probe_error"].as_str(),
            mine["reachable_at"].as_str()
        ),
        (Some(true), Some(false), Some("private address"), None)
    );
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(anyone.get("/api/v1/public/stats").await.body["servers"], 0);
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(
        (page.body["online"].as_bool(), page.body["address"].as_str()),
        (Some(false), None),
        "its page shows it offline"
    );
    // Reached more than three minutes ago: still not listed.
    reached(env, &server_id, 200).await;
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(
        owner
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .body["reachable"],
        false
    );
    reached(env, &server_id, 0).await;
    let mine = owner.get(&format!("/api/v1/servers/{server_id}")).await;
    assert_eq!(mine.body["reachable"], true);
    assert!(mine.body["reachable_at"].is_string());
    let page = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(page.body["online"], true);

    // Listed publicly, at the address the request came from.
    let list = anyone.get("/api/v1/public/servers").await;
    assert_eq!(list.body["total"], 1);
    let entry = &list.body["servers"][0];
    assert_eq!(
        (
            entry["address"].as_str(),
            entry["port"].as_i64(),
            entry["players"].as_i64()
        ),
        (Some("203.0.113.7"), Some(30120), Some(12))
    );
    assert_eq!(
        entry["tags"],
        json!([]),
        "a page an older server sends from server.cfg is ignored"
    );
    assert!(
        list.headers
            .get("cache-control")
            .unwrap()
            .to_str()
            .unwrap()
            .contains("max-age")
    );
    assert_eq!(
        anyone.get("/api/v1/public/servers?q=nomatch").await.body["total"],
        0
    );
    let mine = owner.get(&format!("/api/v1/servers/{server_id}")).await;
    assert_eq!(
        (mine.body["online"].as_bool(), mine.body["players"].as_i64()),
        (Some(true), Some(12))
    );

    // A clean stop frees the key at once.
    assert_eq!(
        game.post("/api/v1/game/release", json!({ "instance_id": first }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        game.post("/api/v1/game/session", session(second))
            .await
            .status,
        StatusCode::OK
    );

    // Unlisting hides it; rotating the key cuts the running server off.
    let r = owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": false })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    let r = owner
        .post(&format!("/api/v1/servers/{server_id}/license"), json!({}))
        .await;
    let new_key = r.body["license_key"].as_str().unwrap().to_owned();
    assert_ne!(new_key, key);
    let r = game
        .post("/api/v1/game/heartbeat", json!({ "instance_id": second }))
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "license_invalid")
    );
    game.auth = Some(format!("License {new_key}"));
    assert_eq!(
        game.post("/api/v1/game/heartbeat", json!({ "instance_id": second }))
            .await
            .code(),
        "lease_lost"
    );

    // Another user cannot see or touch it.
    let mut stranger = verified(env, "10.0.3.3", "stranger", "stranger@example.com").await;
    assert_eq!(
        stranger
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let r = stranger
        .call(
            Method::DELETE,
            &format!("/api/v1/servers/{server_id}"),
            None,
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

/// The probe's claims and results, on a database no API instance runs against (so no probe loop
/// claims anything meanwhile).
async fn probe_claims(pg: &PostgreSQL) {
    use romevi_portal_api::probe::{Due, claim, record};
    use uuid::Uuid;
    pg.create_database("claims").await.unwrap();
    let db = sqlx::PgPool::connect(&pg.settings().url("claims"))
        .await
        .unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let owner = Uuid::new_v4();
    sqlx::query("INSERT INTO users (id, username, nickname) VALUES ($1, 'claimer', 'Claimer')")
        .bind(owner)
        .execute(&db)
        .await
        .unwrap();
    // (probed so many seconds ago, or never; expires in so many seconds)
    let leases: [(Option<f64>, f64); 5] = [
        (None, 60.0),
        (None, 60.0),
        (Some(120.0), 60.0),
        (Some(10.0), 60.0),
        (None, -1.0),
    ];
    let mut ids = Vec::new();
    for (i, (probed, expires)) in leases.iter().enumerate() {
        let id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO servers (id, owner_id, name, license_hash, license_prefix) \
             VALUES ($1, $2, $3, sha256(convert_to($3, 'UTF8')), 'romevi_sk_x')",
        )
        .bind(id)
        .bind(owner)
        .bind(format!("Server {i}"))
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO server_leases (server_id, instance_id, address, port, hostname, game_mode, version, \
                 expires_at, probed_at) \
             VALUES ($1, $1, $2::inet, 46060, '', '', '', now() + make_interval(secs => $3), \
                 now() - make_interval(secs => $4))",
        )
        .bind(id)
        .bind(format!("198.51.100.{i}"))
        .bind(expires)
        .bind(probed)
        .execute(&db)
        .await
        .unwrap();
        ids.push(id);
    }

    // Two instances claiming at once share the leases due (never probed, or not for 50 seconds,
    // and live); none is claimed twice.
    let (a, b) = tokio::join!(claim(&db, 2), claim(&db, 2));
    let mut claimed: Vec<Uuid> = a
        .unwrap()
        .into_iter()
        .chain(b.unwrap())
        .map(|d| d.server_id)
        .collect();
    claimed.sort();
    let mut due = vec![ids[0], ids[1], ids[2]];
    due.sort();
    assert_eq!(claimed, due);
    assert!(
        claim(&db, 32).await.unwrap().is_empty(),
        "claimed for 50 seconds"
    );
    sqlx::query(
        "UPDATE server_leases SET probed_at = now() - interval '51 seconds' WHERE server_id = $1",
    )
    .bind(ids[3])
    .execute(&db)
    .await
    .unwrap();
    let again = claim(&db, 32).await.unwrap();
    let probed = |id: Uuid, address: &str, port: i32, key: Option<Vec<u8>>| Due {
        server_id: id,
        address: address.to_owned(),
        port,
        version: String::new(),
        transport_key: key,
    };
    assert_eq!(again, vec![probed(ids[3], "198.51.100.3", 46060, None)]);

    // A result is stored only on the lease probed (same address, port and key); success sets
    // reachable_at, failure keeps it and says why.
    let reachable_at = |id: Uuid| {
        let db = db.clone();
        async move {
            sqlx::query_as::<_, (Option<time::OffsetDateTime>, Option<String>)>(
                "SELECT reachable_at, probe_error FROM server_leases WHERE server_id = $1",
            )
            .bind(id)
            .fetch_one(&db)
            .await
            .unwrap()
        }
    };
    let lease = probed(ids[0], "198.51.100.0", 46060, None);
    for other in [
        probed(ids[0], "198.51.100.0", 46061, None),
        probed(ids[0], "198.51.100.9", 46060, None),
        probed(ids[0], "198.51.100.0", 46060, Some(vec![7; 32])),
    ] {
        assert!(!record(&db, &other, Ok(())).await.unwrap());
    }
    assert_eq!(reachable_at(ids[0]).await, (None, None));
    assert!(record(&db, &lease, Ok(())).await.unwrap(), "listed now");
    let (first, error) = reachable_at(ids[0]).await;
    assert!(first.is_some() && error.is_none());
    assert!(
        !record(&db, &lease, Ok(())).await.unwrap(),
        "already listed"
    );
    assert!(!record(&db, &lease, Err("timed out")).await.unwrap());
    let (after, error) = reachable_at(ids[0]).await;
    assert!(after.is_some() && after >= first);
    assert_eq!(error.as_deref(), Some("timed out"));

    // A protocol 17 lease is claimed with its version and key, and its result is stored only
    // while it still has that key.
    sqlx::query(
        "UPDATE server_leases SET version = '17', transport_key = $2, probed_at = NULL WHERE server_id = $1",
    )
    .bind(ids[1])
    .bind(&[9u8; 32][..])
    .execute(&db)
    .await
    .unwrap();
    let claimed = claim(&db, 32).await.unwrap();
    let quic = Due {
        version: "17".into(),
        ..probed(ids[1], "198.51.100.1", 46060, Some(vec![9; 32]))
    };
    assert_eq!(claimed, vec![quic.clone()]);
    assert!(
        !record(&db, &probed(ids[1], "198.51.100.1", 46060, None), Ok(()))
            .await
            .unwrap()
    );
    assert!(!record(&db, &quic, Err("identity mismatch")).await.unwrap());
    assert_eq!(
        reachable_at(ids[1]).await.1.as_deref(),
        Some("identity mismatch")
    );
    assert!(record(&db, &quic, Ok(())).await.unwrap(), "listed now");
    db.close().await;
}

/// The claims of a join ticket (not checked here: the launcher tests check the signature).
fn ticket_claims(ticket: &str) -> Value {
    let payload = ticket.split('.').nth(1).unwrap();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

/// Protocol 17 servers report their key with the session; the portal keeps it on the lease,
/// shows it with the list, the page and the owner's view, and hands it out with join tickets.
async fn server_keys(env: &Env) {
    let mut owner = verified(env, "10.0.13.1", "keyowner", "keyowner@example.com").await;
    let r = owner
        .post("/api/v1/servers", json!({ "name": "Keyed" }))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let server_id = r.body["server"]["id"].as_str().unwrap().to_owned();
    let mut game = Client::new(env, "203.0.113.30");
    game.auth = Some(format!(
        "License {}",
        r.body["license_key"].as_str().unwrap()
    ));
    let instance = uuid::Uuid::new_v4();
    let session = |version: &str, key: Option<&str>| {
        let mut body = json!({ "instance_id": instance, "port": 46060, "hostname": "Keyed", "version": version, "max_players": 8 });
        if let Some(key) = key {
            body["key"] = json!(key);
        }
        body
    };
    let path = format!("/api/v1/servers/{server_id}");

    // Protocol 17 needs a key; any key must be 64 hex digits.
    for bad in [
        session("17", None),
        session("17", Some("nope")),
        session("17", Some(&"g".repeat(64))),
        session("17", Some(&"ab".repeat(33))),
        session("16", Some(&"ab".repeat(31))),
    ] {
        let r = game.post("/api/v1/game/session", bad.clone()).await;
        assert_eq!(
            (r.status, r.code()),
            (StatusCode::BAD_REQUEST, "invalid_key"),
            "{bad}"
        );
    }
    assert_eq!(
        owner.get(&path).await.body["online"],
        false,
        "no lease taken"
    );
    // A server before protocol 17 sends none: refused.
    let r = game.post("/api/v1/game/session", session("16", None)).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_key")
    );

    // Stored as reported (either case), shown lower-case to the owner.
    let key = "ab".repeat(32);
    let r = game
        .post(
            "/api/v1/game/session",
            session("17", Some(&key.to_uppercase())),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let mine = probed(&mut owner, &server_id).await;
    assert_eq!(
        (mine["key"].as_str(), mine["probe_error"].as_str()),
        (Some(key.as_str()), Some("private address"))
    );

    // Listed: the list, the server and its page carry the key.
    reached(env, &server_id, 0).await;
    let mut anyone = Client::new(env, "10.0.13.9");
    let list = anyone.get("/api/v1/public/servers").await;
    assert_eq!(list.body["total"], 1);
    assert_eq!(list.body["servers"][0]["key"], key.as_str());
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}"))
            .await
            .body["key"],
        key.as_str()
    );
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .body["key"],
        key.as_str()
    );

    // The join answer and the ticket carry the key of the server named; without one, neither.
    let (_browser, mut launcher, _) = launcher_player(env, "keyplayer", "10.0.13.2").await;
    let join = |server: Option<&str>| {
        let mut body = json!({ "audience": "cd".repeat(32) });
        if let Some(server) = server {
            body["server"] = json!(server);
        }
        body
    };
    let r = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["key"], key.as_str());
    let claims = ticket_claims(r.body["ticket"].as_str().unwrap());
    assert_eq!(
        (claims["key"].as_str(), claims["aud"].as_str()),
        (Some(key.as_str()), Some("cd".repeat(32).as_str()))
    );
    let r = launcher.post("/api/v1/launcher/join", join(None)).await;
    assert_eq!(r.body["key"], Value::Null);
    assert!(
        ticket_claims(r.body["ticket"].as_str().unwrap())
            .get("key")
            .is_none()
    );

    // A new key (the owner lost the server's db folder) replaces the old one at once, and the
    // server is not listed until the portal reached it with the new key.
    let new_key = "ef".repeat(32);
    let r = game
        .post("/api/v1/game/session", session("17", Some(&new_key)))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    env.state.server_list.invalidate().await;
    let mine = owner.get(&path).await.body;
    assert_eq!(
        (
            mine["key"].as_str(),
            mine["reachable"].as_bool(),
            mine["reachable_at"].as_str()
        ),
        (Some(new_key.as_str()), Some(false), None)
    );
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    // Not listed, but running: the join answer still names its key.
    let r = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(r.body["key"], new_key.as_str());
    assert_eq!(
        ticket_claims(r.body["ticket"].as_str().unwrap())["key"],
        new_key.as_str()
    );
    // The same key again keeps what the last probe found.
    reached(env, &server_id, 0).await;
    let r = game
        .post("/api/v1/game/session", session("17", Some(&new_key)))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(owner.get(&path).await.body["reachable"], true);

    // Unlisted by its owner: nobody sees the key but the owner and joining launchers.
    let r = owner
        .call(Method::PATCH, &path, Some(json!({ "listed": false })))
        .await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let r = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(r.body["key"], new_key.as_str());

    // Stopped: no lease, no key.
    assert_eq!(
        game.post("/api/v1/game/release", json!({ "instance_id": instance }))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    let r = launcher
        .post("/api/v1/launcher/join", join(Some(&server_id)))
        .await;
    assert_eq!(r.body["key"], Value::Null);
    assert!(
        ticket_claims(r.body["ticket"].as_str().unwrap())
            .get("key")
            .is_none()
    );
    assert_eq!(owner.get(&path).await.body["key"], Value::Null);
}
fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in files {
        w.start_file(*name, zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

async fn assets_reach_only_their_servers(env: &Env) {
    let mut owner = verified(env, "10.0.4.1", "scripter", "scripter@example.com").await;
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

    let r = owner
        .call(
            Method::PUT,
            &format!("/api/v1/assets/{asset_id}/servers"),
            Some(json!({ "server_ids": [server_id] })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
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
        hex::encode(romevi_portal_api::crypto::sha256(&package)),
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
    let r = thief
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
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // And they cannot assign servers they do not own.
    let r = other.post("/api/v1/assets", json!({ "name": "x" })).await;
    let theirs = r.body["id"].as_str().unwrap().to_owned();
    let r = other
        .call(
            Method::PUT,
            &format!("/api/v1/assets/{theirs}/servers"),
            Some(json!({ "server_ids": [server_id] })),
        )
        .await;
    assert_eq!(r.code(), "invalid_servers");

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
    let r = owner.send(request).await;
    assert_eq!(r.code(), "invalid_package");
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("broken.lua")
    );

    // The owner updates the script: a named version with notes becomes what the server gets.
    let v2 = zip_of(&[
        (
            "bank-heist/manifest.lua",
            "fx_version 'cerulean'\nserver_script 'server.lua'\n",
        ),
        ("bank-heist/server.lua", "print('v2')"),
    ]);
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
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(named("1.1.0", "Faster vault.", &v2)))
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
        .body(Body::from(named("1.1.0", "", &v2)))
        .unwrap();
    assert_eq!(owner.send(request).await.code(), "version_exists");

    // Withdrawing a bad version sends servers back to the previous one; restoring undoes it.
    let path = format!("/api/v1/assets/{asset_id}/versions/{v2_id}");
    let r = owner
        .call(Method::PATCH, &path, Some(json!({ "withdrawn": true })))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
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
}

async fn support_and_admin(env: &Env) {
    let mut user = verified(env, "10.0.5.1", "needshelp", "help@example.com").await;
    let t = user
        .post(
            "/api/v1/support/tickets",
            json!({ "subject": "Server not listed", "category": "server", "body": "Help please" }),
        )
        .await;
    assert_eq!(t.status, StatusCode::CREATED, "{}", t.body);
    let ticket = t.body["id"].as_str().unwrap().to_owned();

    let mut staff = verified(env, "10.0.5.2", "helper", "helper@example.com").await;
    assert_eq!(
        staff.get("/api/v1/support/staff/tickets").await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        staff
            .get(&format!("/api/v1/support/tickets/{ticket}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'helper'")
        .execute(&env.state.db)
        .await
        .unwrap();
    assert_eq!(
        staff
            .get("/api/v1/support/staff/tickets")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let r = staff
        .post(
            &format!("/api/v1/support/tickets/{ticket}/messages"),
            json!({ "body": "On it." }),
        )
        .await;
    assert_eq!(r.body["status"], "answered");
    let seen = user.get(&format!("/api/v1/support/tickets/{ticket}")).await;
    assert_eq!(seen.body["messages"][1]["staff"], true);
    assert_eq!(
        seen.body["messages"][1]["author"],
        Value::Null,
        "staff names stay private"
    );

    // Admin: only for admins; plan changes take effect.
    assert_eq!(
        staff.get("/api/v1/admin/users").await.status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'helper'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = staff
        .call(Method::PUT, "/api/v1/admin/plans/pro", Some(json!({ "name": "Pro", "max_servers": 5, "max_assets": 50, "max_slots": 128, "price_cents": 999 })))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let users = staff.get("/api/v1/admin/users?q=needs").await;
    let uid = users.body[0]["id"].as_str().unwrap().to_owned();
    let r = staff
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "plan_id": "pro" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        user.get("/api/v1/subscription").await.body["plan"]["max_servers"],
        5
    );
    let plans = user.get("/api/v1/plans").await;
    assert_eq!(plans.body.as_array().unwrap().len(), 2);
    // Disabling ends their sessions.
    staff
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "disabled": true })),
        )
        .await;
    assert_eq!(user.get("/api/v1/auth/me").await.body["user"], Value::Null);
}

async fn downloads(env: &Env) {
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
    let r = tool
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
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    tool.auth = Some("Bearer release-token-for-tests".into());
    let r = tool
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
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let launcher = r.body["id"].as_str().unwrap().to_owned();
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
    let r = tool
        .post(
            "/api/v1/releases",
            release("build", "beta", "0.1.0", "x.zip", "releases/missing"),
        )
        .await;
    assert_eq!(r.code(), "missing_file");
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
        let r = tool.post("/api/v1/releases", body).await;
        assert_eq!(
            (r.status, r.body["platform"].as_str()),
            (StatusCode::CREATED, Some(platform)),
            "{}",
            r.body
        );
        // Notes can be written afterwards.
        let path = format!("/api/v1/releases/{}", r.body["id"].as_str().unwrap());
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

const LAUNCHER: &str = "romevi-launcher";
const CALLBACK: &str = "http://127.0.0.1:53682/callback";

/// The address the launcher opens in the browser, without the page's path.
fn authorize_query(challenge: &str, method: &str, redirect: &str, client: &str) -> String {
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

fn query_of(url: &str) -> std::collections::HashMap<String, String> {
    url::Url::parse(url)
        .unwrap()
        .query_pairs()
        .into_owned()
        .collect()
}

/// Approves a launcher sign-in in `browser` with `challenge` and returns the code.
async fn approved_code(browser: &mut Client<'_>, challenge: &str) -> String {
    let query = authorize_query(challenge, "S256", CALLBACK, LAUNCHER);
    let asked = browser
        .get(&format!("/api/v1/oauth/authorize?{query}"))
        .await;
    assert_eq!(asked.body["status"], "ask", "{}", asked.body);
    assert_eq!(asked.body["client_name"], "ROME VI launcher");
    let mut answer: Value = query_of(&format!("http://x/?{query}"))
        .into_iter()
        .map(|(k, v)| (k, Value::String(v)))
        .collect::<serde_json::Map<_, _>>()
        .into();
    answer["approve"] = true.into();
    let a = browser.post("/api/v1/oauth/authorize", answer).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body);
    let redirect = a.body["redirect"].as_str().unwrap();
    assert!(redirect.starts_with(CALLBACK));
    let pairs = query_of(redirect);
    assert_eq!(pairs["state"], "state-0123456789");
    assert_eq!(pairs["iss"], "http://localhost:5173");
    pairs["code"].clone()
}

/// Signs `browser`'s account in to a launcher the way the launcher does (authorization code with
/// PKCE over loopback) and returns its access and refresh tokens.
async fn launcher_tokens(env: &Env, browser: &mut Client<'_>, ip: &str) -> (String, String) {
    let verifier = format!("v{}", "0123456789".repeat(5));
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .encode(romevi_portal_api::crypto::sha256(verifier.as_bytes()));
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
    let t = launcher.form("/api/v1/oauth/token", &exchange).await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    assert_eq!(
        (
            t.body["token_type"].as_str(),
            t.body["expires_in"].as_i64(),
            t.body["scope"].as_str()
        ),
        (Some("Bearer"), Some(3600), Some("launcher"))
    );
    assert_eq!(t.headers.get("cache-control").unwrap(), "no-store");
    // A code works once.
    let again = launcher.form("/api/v1/oauth/token", &exchange).await;
    assert_eq!(
        (again.status, again.body["error"].as_str()),
        (StatusCode::BAD_REQUEST, Some("invalid_grant"))
    );
    (
        t.body["access_token"].as_str().unwrap().to_owned(),
        t.body["refresh_token"].as_str().unwrap().to_owned(),
    )
}

fn bench_fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/bench/valid")
        .join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn launcher_and_bench(env: &Env) {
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
    let c = "c".repeat(43);
    let r = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(&c, "S256", "https://evil.example/callback", LAUNCHER)
        ))
        .await;
    assert_eq!(
        (r.body["status"].as_str(), r.body["error"].as_str()),
        (Some("refused"), Some("invalid_redirect_uri"))
    );
    let r = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(&c, "S256", CALLBACK, "someone-else")
        ))
        .await;
    assert_eq!(r.body["error"], "invalid_client");
    // Other mistakes go back to the program; PKCE is required.
    let r = browser
        .get(&format!(
            "/api/v1/oauth/authorize?{}",
            authorize_query(&c, "plain", CALLBACK, LAUNCHER)
        ))
        .await;
    assert_eq!(r.body["status"], "redirect");
    let back = query_of(r.body["redirect"].as_str().unwrap());
    assert_eq!(
        (back["error"].as_str(), back["state"].as_str()),
        ("invalid_request", "state-0123456789")
    );
    // Declining tells the program so.
    let mut no: Value = query_of(&format!(
        "http://x/?{}",
        authorize_query(&c, "S256", CALLBACK, LAUNCHER)
    ))
    .into_iter()
    .map(|(k, v)| (k, Value::String(v)))
    .collect::<serde_json::Map<_, _>>()
    .into();
    no["approve"] = false.into();
    let r = browser.post("/api/v1/oauth/authorize", no).await;
    assert_eq!(
        query_of(r.body["redirect"].as_str().unwrap())["error"],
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
    let code = approved_code(&mut browser, &c).await;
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
    let r = stranger
        .form(
            "/api/v1/oauth/token",
            &[("grant_type", "authorization_code"), ("code", &code)],
        )
        .await;
    assert_eq!(
        (r.status, r.body["error"].as_str()),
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
    let signins = browser.get("/api/v1/launcher/signins").await;
    assert_eq!(signins.body[0]["device"], "Test PC");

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
    assert_eq!(
        (claims["aud"].as_str(), claims["name"].as_str()),
        (Some(server_key.as_str()), Some("benchy"))
    );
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
        .find(|k| k["kid"] == header["kid"])
        .expect("the signing key is published");
    let x: [u8; 32] = b64
        .decode(jwk["x"].as_str().unwrap())
        .unwrap()
        .try_into()
        .unwrap();
    let signature = ed25519_dalek::Signature::from_slice(&b64.decode(parts[2]).unwrap()).unwrap();
    ed25519_dalek::VerifyingKey::from_bytes(&x)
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
    let r = launcher.post("/api/v1/launcher/reports", report).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let ticket = r.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        r.body["url"],
        format!("http://localhost:5173/support/{ticket}")
    );
    let t = browser
        .get(&format!("/api/v1/support/tickets/{ticket}"))
        .await;
    assert_eq!(
        (t.body["category"].as_str(), t.body["subject"].as_str()),
        (Some("bug"), Some("Install failed: Release"))
    );
    assert_eq!(
        t.body["messages"][0]["body"],
        "== Installing\nERROR: disk full"
    );

    // Refreshing rotates the refresh token; the new access token works.
    let r = launcher
        .form(
            "/api/v1/oauth/token",
            &[
                ("grant_type", "refresh_token"),
                ("client_id", LAUNCHER),
                ("refresh_token", &refresh),
            ],
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let refresh = r.body["refresh_token"].as_str().unwrap().to_owned();
    launcher.auth = Some(format!(
        "Bearer {}",
        r.body["access_token"].as_str().unwrap()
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
    let r = other
        .post("/api/v1/account/password", json!({ "current_password": "a long enough password", "new_password": "another long password" }))
        .await;
    assert!(r.status.is_success(), "{}", r.body);
    assert_eq!(
        copycat.get("/api/v1/launcher/me").await.status,
        StatusCode::UNAUTHORIZED
    );
}

async fn upload_avatar(client: &mut Client<'_>, file: &[u8]) -> Answer {
    let boundary = "romeviboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"me.png\"\r\nContent-Type: image/png\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = client
        .request(Method::POST, "/api/v1/account/avatar")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    client.send(request).await
}

/// The raw answer to a GET with no session: (status, content type, body).
/// The response's `cross-origin-resource-policy`: who may embed it.
async fn resource_policy(env: &Env, path: &str) -> String {
    let request = Request::builder()
        .uri(path)
        .header("x-real-ip", "10.0.9.9")
        .body(Body::empty())
        .unwrap();
    let response = env.app.clone().oneshot(request).await.unwrap();
    response
        .headers()
        .get("cross-origin-resource-policy")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default()
}

async fn fetch(env: &Env, path: &str) -> (StatusCode, String, Vec<u8>) {
    let request = Request::builder()
        .uri(path)
        .header("x-real-ip", "10.0.9.9")
        .body(Body::empty())
        .unwrap();
    let response = env.app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let kind = response
        .headers()
        .get("content-type")
        .map(|v| v.to_str().unwrap().to_owned())
        .unwrap_or_default();
    (
        status,
        kind,
        response
            .into_body()
            .collect()
            .await
            .unwrap()
            .to_bytes()
            .to_vec(),
    )
}

async fn avatars(env: &Env) {
    let picture = |w: u32, h: u32| {
        let mut bytes = Vec::new();
        image::DynamicImage::new_rgb8(w, h)
            .write_to(
                &mut std::io::Cursor::new(&mut bytes),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        bytes
    };
    // An unconfirmed email cannot upload one.
    let mut fresh = register(env, "10.0.9.1", "newface", "newface@example.com").await;
    assert_ne!(
        upload_avatar(&mut fresh, &picture(64, 64)).await.status,
        StatusCode::OK
    );

    let mut user = verified(env, "10.0.9.2", "pictured", "pictured@example.com").await;
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        Value::Null
    );
    let bad = upload_avatar(&mut user, b"definitely not a picture").await;
    assert_eq!(bad.status, StatusCode::BAD_REQUEST, "{}", bad.body);

    let up = upload_avatar(&mut user, &picture(640, 480)).await;
    assert_eq!(up.status, StatusCode::OK, "{}", up.body);
    let first = up.body["avatar_url"].as_str().unwrap().to_owned();
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        first.as_str()
    );
    let (status, kind, png) = fetch(env, &first).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/png"));
    let shown = image::load_from_memory(&png).unwrap();
    assert_eq!((shown.width(), shown.height()), (256, 256));
    // Public pictures may be shown by other origins (the launcher's window); the rest of the API
    // only by this site.
    assert_eq!(resource_policy(env, &first).await, "cross-origin");
    assert_eq!(
        resource_policy(env, "/api/v1/public/servers").await,
        "same-origin"
    );

    // A new picture gets a new address; the old one is gone.
    let second = upload_avatar(&mut user, &picture(100, 300)).await.body["avatar_url"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_ne!(first, second);
    assert_eq!(fetch(env, &first).await.0, StatusCode::NOT_FOUND);
    assert_eq!(fetch(env, &second).await.0, StatusCode::OK);
    assert!(
        !fetch(env, "/api/v1/public/avatars/not-a-user/0123456789abcdef")
            .await
            .0
            .is_success()
    );

    // An admin can take it down; the owner can upload again and remove it themselves.
    let mut admin = verified(env, "10.0.9.3", "moderator", "moderator@example.com").await;
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'moderator'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let listed = admin.get("/api/v1/admin/users?q=pictured").await;
    assert_eq!(listed.body[0]["avatar_url"], second.as_str());
    let uid = listed.body[0]["id"].as_str().unwrap().to_owned();
    let r = admin
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{uid}"),
            Some(json!({ "remove_avatar": true })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        user.get("/api/v1/auth/me").await.body["user"]["avatar_url"],
        Value::Null
    );
    assert_eq!(fetch(env, &second).await.0, StatusCode::NOT_FOUND);
    let again = upload_avatar(&mut user, &picture(50, 50)).await;
    assert_eq!(again.status, StatusCode::OK, "{}", again.body);
    let removed = user
        .call(Method::DELETE, "/api/v1/account/avatar", None)
        .await;
    assert_eq!(removed.status, StatusCode::OK, "{}", removed.body);
    assert_eq!(removed.body["avatar_url"], Value::Null);
}

fn jpeg(w: u32, h: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    image::DynamicImage::new_rgb8(w, h)
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Jpeg,
        )
        .unwrap();
    bytes
}

async fn put_picture(owner: &mut Client<'_>, server_id: &str, kind: &str, file: Vec<u8>) -> Answer {
    let boundary = "romeviboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"page.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
    )
    .into_bytes();
    body.extend(file);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = owner
        .request(
            Method::POST,
            &format!("/api/v1/servers/{server_id}/pictures/{kind}"),
        )
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    owner.send(request).await
}

/// Waits for the probe a new session starts, and answers the owner's view of the server.
async fn probed(owner: &mut Client<'_>, server_id: &str) -> Value {
    for _ in 0..100 {
        let mine = owner
            .get(&format!("/api/v1/servers/{server_id}"))
            .await
            .body;
        if !mine["probe_error"].is_null() || mine["reachable"] == true {
            return mine;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the server was never probed");
}

/// What a successful probe `seconds` ago stores. The portal never connects to the tests' game
/// servers (documentation addresses), so the tests stand in for the probe.
async fn reached(env: &Env, server_id: &str, seconds: i64) {
    sqlx::query(
        "UPDATE server_leases SET reachable_at = now() - make_interval(secs => $2), probe_error = NULL \
         WHERE server_id = $1::uuid",
    )
    .bind(server_id)
    .bind(seconds as f64)
    .execute(&env.state.db)
    .await
    .unwrap();
    env.state.server_list.invalidate().await;
}

/// A server with a license, started by its game server; answers (game client, instance, server id).
async fn running_server<'a>(
    env: &'a Env,
    owner: &mut Client<'a>,
) -> (Client<'a>, uuid::Uuid, String) {
    let r = owner
        .post("/api/v1/servers", json!({ "name": "My label" }))
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let mut game = Client::new(env, "203.0.113.20");
    game.auth = Some(format!(
        "License {}",
        r.body["license_key"].as_str().unwrap()
    ));
    let instance = uuid::Uuid::new_v4();
    let s = game
        .post("/api/v1/game/session", json!({ "instance_id": instance, "port": 46060, "hostname": "Leonida Free Roam", "max_players": 8, "key": "abababababababababababababababababababababababababababababababab" }))
        .await;
    assert_eq!(s.status, StatusCode::OK, "{}", s.body);
    let server_id = r.body["server"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        probed(owner, &server_id).await["probe_error"],
        "private address"
    );
    reached(env, &server_id, 0).await;
    (game, instance, server_id)
}

async fn server_pages(env: &Env) {
    let mut owner = verified(env, "10.0.10.1", "pageowner", "pageowner@example.com").await;
    let (icon, banner) = (jpeg(300, 300), jpeg(900, 300));
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let path = format!("/api/v1/servers/{server_id}");

    // The owner sets the page in the portal.
    let page = json!({
        "name": "Leonida Free Roam",
        "description": "Cruise Leonida with friends.",
        "tags": ["Freeroam"],
        "region": "de",
        "details": [{ "label": "Discord", "value": "https://discord.gg/example" }, { "label": "<b>Rules</b>", "value": "<script>alert(1)</script>" }],
    });
    let r = owner.call(Method::PATCH, &path, Some(page)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(
        (
            r.body["region"].as_str(),
            r.body["details"][0]["label"].as_str()
        ),
        (Some("DE"), Some("Discord"))
    );

    // Each picture is drawn again at its size; anything but a picture is refused, and only the
    // owner may change one.
    assert_eq!(
        put_picture(
            &mut owner,
            &server_id,
            "icon",
            b"<svg onload=alert(1)>".to_vec()
        )
        .await
        .status,
        StatusCode::BAD_REQUEST
    );
    assert_eq!(
        put_picture(&mut owner, &server_id, "logo", icon.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        put_picture(&mut owner, &server_id, "background", banner.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let mut stranger = verified(env, "10.0.10.2", "pagestranger", "pagestranger@example.com").await;
    assert_eq!(
        put_picture(&mut stranger, &server_id, "icon", icon.clone())
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    let r = put_picture(&mut owner, &server_id, "icon", icon.clone()).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert!(r.body["icon_url"].is_string());
    assert_eq!(
        put_picture(&mut owner, &server_id, "banner", banner.clone())
            .await
            .status,
        StatusCode::OK
    );

    // The list carries the icon only; the page carries everything, as plain text.
    let mut anyone = Client::new(env, "10.0.10.9");
    game.post(
        "/api/v1/game/heartbeat",
        json!({ "instance_id": instance, "players": 5, "max_players": 8 }),
    )
    .await;
    let entry = anyone.get("/api/v1/public/servers").await.body["servers"][0].clone();
    assert_eq!(
        entry["name"], "Leonida Free Roam",
        "the name the owner set, not sv_hostname"
    );
    assert!(entry.get("banner_url").is_none());
    assert_eq!(entry["region"], "DE", "the country, upper-case");
    let icon_url = entry["icon_url"].as_str().unwrap().to_owned();
    let (status, kind, png) = fetch(env, &icon_url).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/png"));
    assert_eq!(image::load_from_memory(&png).unwrap().width(), 192);
    let p = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(p.status, StatusCode::OK, "{}", p.body);
    assert_eq!(
        (
            p.body["region"].as_str(),
            p.body["peak_24h"].as_i64(),
            p.body["players"].as_i64()
        ),
        (Some("DE"), Some(5), Some(5))
    );
    assert_eq!(p.body["tags"], json!(["freeroam"]));
    assert_eq!(
        p.body["details"][1]["value"], "<script>alert(1)</script>",
        "stored as text; the website escapes it"
    );
    let banner_url = p.body["banner_url"].as_str().unwrap().to_owned();
    let (status, kind, jpg) = fetch(env, &banner_url).await;
    assert_eq!((status, kind.as_str()), (StatusCode::OK, "image/jpeg"));
    assert_eq!(image::load_from_memory(&jpg).unwrap().height(), 300);

    // A server restart changes nothing of the page, whatever its server.cfg says.
    let restart = json!({ "instance_id": instance, "port": 46060, "hostname": "Other", "max_players": 8, "key": "abababababababababababababababababababababababababababababababab", "page": { "description": "from cfg", "pictures": {} } });
    assert_eq!(
        game.post("/api/v1/game/session", restart).await.status,
        StatusCode::OK
    );
    let p = anyone
        .get(&format!("/api/v1/public/servers/{server_id}/page"))
        .await;
    assert_eq!(
        (p.body["name"].as_str(), p.body["description"].as_str()),
        (
            Some("Leonida Free Roam"),
            Some("Cruise Leonida with friends.")
        )
    );
    assert_eq!(fetch(env, &banner_url).await.0, StatusCode::OK);

    // A replaced picture is gone; a removed one too.
    let r = put_picture(&mut owner, &server_id, "banner", jpeg(1200, 400)).await;
    assert_ne!(r.body["banner_url"].as_str(), Some(banner_url.as_str()));
    assert_eq!(fetch(env, &banner_url).await.0, StatusCode::NOT_FOUND);
    let r = owner
        .call(Method::DELETE, &format!("{path}/pictures/banner"), None)
        .await;
    assert_eq!(
        (r.status, r.body["banner_url"].clone()),
        (StatusCode::OK, Value::Null)
    );
    assert_eq!(fetch(env, &icon_url).await.0, StatusCode::OK);

    // Deceptive text and unknown countries are refused.
    let r = owner
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "description": "innocent\u{202e}txt.exe" })),
        )
        .await;
    assert_eq!(r.code(), "invalid_description");
    for region in ["moon", "eu-west", "EU"] {
        let r = owner
            .call(Method::PATCH, &path, Some(json!({ "region": region })))
            .await;
        assert_eq!(r.code(), "invalid_region", "{region}");
    }
    let r = owner
        .call(
            Method::PATCH,
            &path,
            Some(json!({ "details": [{ "label": "", "value": "x" }] })),
        )
        .await;
    assert_eq!(r.code(), "invalid_detail_label");

    // Unlisted: no page and no pictures.
    owner
        .call(Method::PATCH, &path, Some(json!({ "listed": false })))
        .await;
    assert_eq!(
        anyone
            .get(&format!("/api/v1/public/servers/{server_id}/page"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(fetch(env, &icon_url).await.0, StatusCode::NOT_FOUND);
}

async fn friends_and_reports(env: &Env) {
    let mut ana = verified(env, "10.0.11.1", "ana", "ana@example.com").await;
    // Without Stream, messages are off.
    assert_eq!(
        ana.get("/api/v1/chat/token").await.status,
        StatusCode::SERVICE_UNAVAILABLE
    );
    let mut ben = verified(env, "10.0.11.2", "ben", "ben@example.com").await;
    let mut cat = verified(env, "10.0.11.3", "cat", "cat@example.com").await;
    let ben_id = ben.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let ana_id = ana.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // A request, then acceptance.
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "nobody" }))
            .await
            .code(),
        "unknown_player"
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ana" }))
            .await
            .code(),
        "self"
    );
    let r = ana
        .post("/api/v1/friends/requests", json!({ "username": "@Ben" }))
        .await;
    assert_eq!(r.body["status"], "requested", "{}", r.body);
    assert_eq!(
        ana.get("/api/v1/friends").await.body["outgoing"][0]["username"],
        "ben"
    );
    let theirs = ben.get("/api/v1/friends").await;
    assert_eq!(theirs.body["incoming"][0]["username"], "ana");
    assert_eq!(
        ben.post(&format!("/api/v1/friends/{ana_id}/accept"), json!({}))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .code(),
        "already_friends"
    );

    // Two people asking each other become friends.
    cat.post("/api/v1/friends/requests", json!({ "username": "ana" }))
        .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "cat" }))
            .await
            .body["status"],
        "friends"
    );
    assert_eq!(
        ana.get("/api/v1/friends").await.body["friends"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // Ben plays on a listed server: Ana sees which one.
    let mut owner = verified(env, "10.0.11.4", "hoster", "hoster@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let r = game
        .post("/api/v1/game/heartbeat", json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [ben_id, "not-an-id"] }))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let list = ana.get("/api/v1/friends").await.body;
    let first = &list["friends"][0];
    assert_eq!(
        (first["username"].as_str(), first["playing"].as_bool()),
        (Some("ben"), Some(true)),
        "playing friends first"
    );
    assert_eq!(
        (
            first["server"]["id"].as_str(),
            first["server"]["name"].as_str()
        ),
        (Some(server_id.as_str()), Some("My label"))
    );
    assert_eq!(list["friends"][1]["server"], Value::Null);
    // Online: playing, or read the friends list lately (Ben has; Cat has not).
    assert_eq!(first["online"], true);
    assert_eq!(
        (
            list["friends"][1]["username"].as_str(),
            list["friends"][1]["online"].as_bool()
        ),
        (Some("cat"), Some(false))
    );
    // Unlisted: playing, but where stays private. Leaving clears it.
    owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": false })),
        )
        .await;
    let first = ana.get("/api/v1/friends").await.body["friends"][0].clone();
    assert_eq!(
        (first["playing"].as_bool(), first["server"].clone()),
        (Some(true), Value::Null)
    );
    game.post(
        "/api/v1/game/heartbeat",
        json!({ "instance_id": instance, "players": 0, "max_players": 8, "accounts": [] }),
    )
    .await;
    let ben_now = ana.get("/api/v1/friends").await.body["friends"][0].clone();
    assert_eq!(
        (ben_now["playing"].as_bool(), ben_now["online"].as_bool()),
        (Some(false), Some(true)),
        "still online: Ben read the list a moment ago"
    );

    // Removing, then blocking: no requests either way until unblocked.
    assert_eq!(
        ana.call(Method::DELETE, &format!("/api/v1/friends/{ben_id}"), None)
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ana.call(
            Method::PUT,
            &format!("/api/v1/friends/{ben_id}/block"),
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        ben.post("/api/v1/friends/requests", json!({ "username": "ana" }))
            .await
            .code(),
        "cannot_add"
    );
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .code(),
        "blocked"
    );
    assert_eq!(
        ana.get("/api/v1/friends").await.body["blocked"][0]["username"],
        "ben"
    );
    ana.call(
        Method::DELETE,
        &format!("/api/v1/friends/{ben_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "ben" }))
            .await
            .body["status"],
        "requested"
    );

    // Reports reach staff, once per open report.
    let report = json!({ "kind": "player", "target": ben_id, "reason": "cheating", "details": "Flying cars." });
    assert_eq!(
        ana.post("/api/v1/reports", report.clone()).await.status,
        StatusCode::ACCEPTED
    );
    assert_eq!(
        ana.post("/api/v1/reports", report).await.status,
        StatusCode::ACCEPTED
    );
    let r = ana
        .post(
            "/api/v1/reports",
            json!({ "kind": "player", "target": ben_id, "reason": "made_up" }),
        )
        .await;
    assert_eq!(r.code(), "invalid_reason");
    owner
        .call(
            Method::PATCH,
            &format!("/api/v1/servers/{server_id}"),
            Some(json!({ "listed": true })),
        )
        .await;
    let r = cat
        .post(
            "/api/v1/reports",
            json!({ "kind": "server", "target": server_id, "reason": "scam" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
    assert_eq!(
        cat.get("/api/v1/reports/staff").await.status,
        StatusCode::FORBIDDEN
    );
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'cat'")
        .execute(&env.state.db)
        .await
        .unwrap();
    let queue = cat.get("/api/v1/reports/staff").await.body;
    assert_eq!(queue.as_array().unwrap().len(), 2, "{queue}");
    assert_eq!(
        (queue[1]["kind"].as_str(), queue[1]["target_name"].as_str()),
        (Some("player"), Some("ben"))
    );
    let id = queue[0]["id"].as_str().unwrap();
    assert_eq!(
        cat.post(&format!("/api/v1/reports/{id}/close"), json!({}))
            .await
            .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        cat.get("/api/v1/reports/staff")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        cat.get("/api/v1/reports/staff?closed=true")
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
}

async fn id_of(c: &mut Client<'_>) -> String {
    c.get("/api/v1/auth/me").await.body["user"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn befriend(a: &mut Client<'_>, b: &mut Client<'_>, b_name: &str) {
    a.post("/api/v1/friends/requests", json!({ "username": b_name }))
        .await;
    let a_id = id_of(a).await;
    let r = b
        .post(&format!("/api/v1/friends/{a_id}/accept"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
}

async fn profiles_and_messages(env: &Env, calls: &StreamCalls) {
    let mut ana = verified(env, "10.0.12.1", "ana", "ana@example.com").await;
    let mut ben = verified(env, "10.0.12.2", "ben", "ben@example.com").await;
    let mut cat = verified(env, "10.0.12.3", "cat", "cat@example.com").await;
    let mut dan = verified(env, "10.0.12.4", "dan", "dan@example.com").await;
    let (ana_id, ben_id, cat_id, dan_id) = (
        id_of(&mut ana).await,
        id_of(&mut ben).await,
        id_of(&mut cat).await,
        id_of(&mut dan).await,
    );
    befriend(&mut ana, &mut ben, "ben").await;
    befriend(&mut ana, &mut cat, "cat").await;

    // A profile, and who sees what on it.
    let r = ben
        .call(
            Method::PATCH,
            "/api/v1/account/profile",
            Some(json!({ "about": "Racing on weekends." })),
        )
        .await;
    assert_eq!(r.body["about"], "Racing on weekends.", "{}", r.body);
    assert_eq!(
        r.body["nickname"], "ben",
        "the nickname stays when left out"
    );
    let privacy = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" });
    let r = ben
        .call(Method::PUT, "/api/v1/account/privacy", Some(privacy))
        .await;
    assert_eq!(r.body["privacy"]["show_about"], "friends", "{}", r.body);
    assert_eq!(
        ben.call(
            Method::PUT,
            "/api/v1/account/privacy",
            Some(json!({ "show_about": "all", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" }))
        )
        .await
        .code(),
        "invalid_privacy"
    );
    let seen = ana.get("/api/v1/users/ben").await;
    assert_eq!(seen.status, StatusCode::OK, "{}", seen.body);
    assert_eq!(seen.body["about"], "Racing on weekends.");
    assert_eq!(seen.body["servers"], Value::Null, "servers: nobody");
    assert_eq!(seen.body["assets"], json!([]), "assets: friends");
    assert_eq!(seen.body["relation"]["friend"], "friends");
    assert_eq!(seen.body["relation"]["can_message"], true);
    let stranger = dan.get(&format!("/api/v1/users/{ben_id}")).await;
    assert_eq!(stranger.body["username"], "ben", "by id too");
    assert_eq!(stranger.body["about"], Value::Null);
    assert_eq!(stranger.body["assets"], Value::Null);
    assert_eq!(stranger.body["relation"]["can_request"], true);
    assert_eq!(stranger.body["relation"]["can_message"], false);
    let own = ben.get("/api/v1/users/@ben").await;
    assert_eq!(own.body["relation"]["me"], true);
    assert_eq!(own.body["servers"], json!([]), "you see your own");
    let anonymous = Client::new(env, "10.0.12.9").get("/api/v1/users/ben").await;
    assert_eq!(anonymous.body["relation"], Value::Null);
    assert_eq!(
        ana.get("/api/v1/users/nobody").await.status,
        StatusCode::NOT_FOUND
    );

    // Someone who takes no friend requests.
    let closed = json!({ "show_about": "everyone", "show_servers": "everyone", "show_assets": "friends", "friend_requests": "nobody", "messages": "friends" });
    dan.call(Method::PUT, "/api/v1/account/privacy", Some(closed))
        .await;
    assert_eq!(
        ana.post("/api/v1/friends/requests", json!({ "username": "dan" }))
            .await
            .code(),
        "not_accepting"
    );
    assert_eq!(
        ana.get("/api/v1/users/dan").await.body["relation"]["can_request"],
        false
    );

    // A block hides everything from the one blocked.
    ben.call(
        Method::PUT,
        &format!("/api/v1/friends/{dan_id}/block"),
        None,
    )
    .await;
    let blocked = dan.get("/api/v1/users/ben").await;
    assert_eq!(blocked.status, StatusCode::OK);
    assert_eq!(
        (
            &blocked.body["servers"],
            &blocked.body["relation"]["can_request"]
        ),
        (&Value::Null, &json!(false))
    );
    ben.call(
        Method::DELETE,
        &format!("/api/v1/friends/{dan_id}/block"),
        None,
    )
    .await;

    // The browser's token for Stream: its own user, and it is in Stream from then on.
    let t = ana.get("/api/v1/chat/token").await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    assert_eq!(
        (
            &t.body["api_key"],
            &t.body["user_id"],
            &t.body["channel_type"]
        ),
        (&json!("test-key"), &json!(ana_id), &json!("romevi"))
    );
    assert_eq!(t.body["token"].as_str().unwrap().split('.').count(), 3);
    let upserts = stream_calls(calls, "POST", "/api/v2/users");
    assert_eq!(
        upserts.last().unwrap()["users"][&ana_id]["role"],
        "user",
        "{upserts:?}"
    );
    assert_eq!(
        Client::new(env, "10.0.12.9")
            .get("/api/v1/chat/token")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );

    // Direct messages: friends only, one conversation per pair.
    let d = ana
        .post("/api/v1/chat/direct", json!({ "user": ben_id }))
        .await;
    assert_eq!(d.status, StatusCode::OK, "{}", d.body);
    let direct = d.body["id"].as_str().unwrap().to_owned();
    assert_eq!(
        ben.post("/api/v1/chat/direct", json!({ "user": ana_id }))
            .await
            .body["id"],
        json!(direct)
    );
    let made = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/query"),
    );
    assert_eq!(made.len(), 1, "made once");
    assert_eq!(made[0]["data"]["created_by_id"], json!(ana_id));
    assert_eq!(made[0]["data"]["members"].as_array().unwrap().len(), 2);
    let r = ana
        .post("/api/v1/chat/direct", json!({ "user": dan_id }))
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::FORBIDDEN, "not_friends"));

    let send = format!("/api/v1/chat/conversations/{direct}/messages");
    let r = ana.post(&send, json!({ "text": "  hi ben  " })).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let sent = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{direct}/message"),
    );
    assert_eq!(
        sent[0]["message"],
        json!({ "text": "hi ben", "user_id": ana_id })
    );
    assert_eq!(
        ana.post(&send, json!({ "text": " " })).await.code(),
        "invalid_message"
    );
    assert_eq!(
        ana.post(&send, json!({ "text": "x".repeat(2001) }))
            .await
            .code(),
        "invalid_message"
    );
    assert_eq!(
        dan.post(&send, json!({ "text": "let me in" })).await.status,
        StatusCode::NOT_FOUND,
        "only members"
    );
    assert_eq!(
        dan.get(&format!("/api/v1/chat/conversations/{direct}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        ben.post(
            &format!("/api/v1/chat/conversations/{direct}/read"),
            json!({})
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );

    // Someone who takes no messages, then a block: the conversation stays readable, not writable.
    let quiet = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "nobody" });
    ben.call(Method::PUT, "/api/v1/account/privacy", Some(quiet))
        .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "cannot_message"
    );
    let open = json!({ "show_about": "friends", "show_servers": "nobody", "show_assets": "friends", "friend_requests": "everyone", "messages": "friends" });
    ben.call(Method::PUT, "/api/v1/account/privacy", Some(open))
        .await;
    ben.call(
        Method::PUT,
        &format!("/api/v1/friends/{ana_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "cannot_message"
    );
    let view = ana
        .get(&format!("/api/v1/chat/conversations/{direct}"))
        .await;
    assert_eq!(
        (&view.body["can_send"], &view.body["reason"]),
        (&json!(false), &json!("cannot_message"))
    );
    ben.call(
        Method::DELETE,
        &format!("/api/v1/friends/{ana_id}/block"),
        None,
    )
    .await;
    assert_eq!(
        ana.post(&send, json!({ "text": "hello?" })).await.code(),
        "not_friends",
        "a block ended the friendship"
    );

    // Groups: the owner adds friends who take messages.
    let r = ana
        .post(
            "/api/v1/chat/groups",
            json!({ "name": "Crew", "members": [cat_id, dan_id] }),
        )
        .await;
    assert_eq!(r.code(), "cannot_add", "{}", r.body);
    let r = ana
        .post(
            "/api/v1/chat/groups",
            json!({ "name": "Crew", "members": [cat_id] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let group = r.body["id"].as_str().unwrap().to_owned();
    let made = stream_calls(
        calls,
        "POST",
        &format!("/api/v2/chat/channels/romevi/{group}/query"),
    );
    assert_eq!(made[0]["data"]["custom"]["name"], "Crew");
    let r = cat
        .post(
            &format!("/api/v1/chat/conversations/{group}/messages"),
            json!({ "text": "yo" }),
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    assert_eq!(
        cat.call(
            Method::PATCH,
            &format!("/api/v1/chat/groups/{group}"),
            Some(json!({ "name": "Mine" }))
        )
        .await
        .code(),
        "not_owner"
    );
    let r = ana
        .call(
            Method::PATCH,
            &format!("/api/v1/chat/groups/{group}"),
            Some(json!({ "name": "The crew" })),
        )
        .await;
    assert_eq!(r.body["name"], "The crew", "{}", r.body);
    assert_eq!(
        ana.post(
            &format!("/api/v1/chat/groups/{group}/members"),
            json!({ "members": [ben_id] })
        )
        .await
        .code(),
        "cannot_add",
        "no longer friends"
    );
    assert_eq!(
        cat.call(
            Method::DELETE,
            &format!("/api/v1/chat/groups/{group}/members/{ana_id}"),
            None
        )
        .await
        .code(),
        "not_owner"
    );
    // The owner leaves: the group passes to cat; then cat leaves and it is gone.
    assert_eq!(
        ana.call(
            Method::DELETE,
            &format!("/api/v1/chat/groups/{group}/members/{ana_id}"),
            None
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    let view = cat
        .get(&format!("/api/v1/chat/conversations/{group}"))
        .await;
    assert_eq!(view.body["owner_id"], json!(cat_id), "{}", view.body);
    assert_eq!(view.body["members"].as_array().unwrap().len(), 1);
    assert_eq!(
        ana.get(&format!("/api/v1/chat/conversations/{group}"))
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    cat.call(
        Method::DELETE,
        &format!("/api/v1/chat/groups/{group}/members/{cat_id}"),
        None,
    )
    .await;
    assert_eq!(
        stream_calls(
            calls,
            "DELETE",
            &format!("/api/v2/chat/channels/romevi/{group}")
        )
        .len(),
        1
    );

    // A ticket's owner and the staff hear that it changed; nothing about what it says.
    let t = ana
        .post(
            "/api/v1/support/tickets",
            json!({ "subject": "Help please", "category": "account", "body": "Something broke." }),
        )
        .await;
    assert_eq!(t.status, StatusCode::CREATED, "{}", t.body);
    let ticket = t.body["id"].clone();
    let event = format!("/api/v2/chat/users/{ana_id}/event");
    let mut heard = Vec::new();
    for _ in 0..50 {
        heard = stream_calls(calls, "POST", &event);
        if !heard.is_empty() {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(
        heard[0]["event"],
        json!({ "type": "ticket_updated", "custom": { "ticket": ticket } })
    );

    // The launcher reaches the friends list with its token.
    let (access, _) = launcher_tokens(env, &mut ana, "10.0.12.5").await;
    let mut launcher = Client::new(env, "10.0.12.5");
    launcher.auth = Some(format!("Bearer {access}"));
    let f = launcher.get("/api/v1/launcher/friends").await;
    assert_eq!(f.status, StatusCode::OK, "{}", f.body);
    assert_eq!(f.body["friends"][0]["username"], "cat");
    let r = launcher
        .post(
            "/api/v1/launcher/friends/requests",
            json!({ "username": "ben" }),
        )
        .await;
    assert_eq!(r.body["status"], "requested", "{}", r.body);
    assert_eq!(
        Client::new(env, "10.0.12.6")
            .get("/api/v1/launcher/friends")
            .await
            .status,
        StatusCode::UNAUTHORIZED
    );
}

// ---- Telemetry ------------------------------------------------------------------------------

use romevi_portal_api::telemetry::wire::{self, Batch, EntityKind, Header, Record};

fn telemetry_batch(server: uuid::Uuid, session: uuid::Uuid, seq: u32) -> Batch {
    let now = time::OffsetDateTime::now_utc().unix_timestamp() as u64 * 1000;
    Batch {
        header: Header {
            server,
            session,
            seq,
            client_build: 12,
            base_unix_ms: now,
            base_session_ms: 5_000,
        },
        players: vec![(2, uuid::Uuid::new_v4())],
        records: vec![
            Record::Position {
                t: 0,
                x: 100.0,
                y: -200.0,
                z: 30.5,
                heading: 180.0,
            },
            Record::Position {
                t: 100,
                x: 100.5,
                y: -200.0,
                z: 30.5,
                heading: 181.0,
            },
            Record::Shot {
                t: 120,
                weapon: 0x1B06_D571,
                origin: [100.5, -200.0, 31.2],
                direction: [0.6, 0.8, 0.0],
            },
            Record::Hit {
                t: 121,
                entity_kind: EntityKind::Player,
                entity: 2,
                weapon: 0x1B06_D571,
                bone: 31086,
                distance: 20.0,
            },
        ],
    }
}

fn packed(batch: &Batch) -> Vec<u8> {
    zstd::encode_all(&wire::encode::batch(batch)[..], 3).unwrap()
}

async fn send_batch(game: &mut Client<'_>, body: Vec<u8>, content_type: &str) -> Answer {
    let request = game
        .request(Method::POST, "/api/v1/telemetry/batches")
        .header("content-type", content_type)
        .body(Body::from(body))
        .unwrap();
    game.send(request).await
}

const TELEMETRY: &str = "application/vnd.romevi.telemetry+zstd";

/// A player's game with a telemetry token for `server`; also returns the player's browser.
async fn telemetry_player<'a>(
    env: &'a Env,
    name: &str,
    ip: &str,
    server: &str,
) -> (Client<'a>, Client<'a>) {
    let mut browser = verified(env, ip, name, &format!("{name}@example.com")).await;
    let (access, _) = launcher_tokens(env, &mut browser, ip).await;
    let mut launcher = Client::new(env, ip);
    launcher.auth = Some(format!("Bearer {access}"));
    let t = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server }))
        .await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    assert_eq!(t.body["expires_in"], 3600);
    assert_eq!(
        t.body["url"],
        "http://localhost:5173/api/v1/telemetry/batches"
    );
    let mut game = Client::new(env, ip);
    game.auth = Some(format!("Bearer {}", t.body["token"].as_str().unwrap()));
    (browser, game)
}

async fn telemetry_files(env: &Env, account: &str) -> Vec<String> {
    use futures::TryStreamExt;
    let store = env.state.telemetry.as_ref().unwrap().store().clone();
    let prefix = object_store::path::Path::from(format!("telemetry/v1/account={account}"));
    store
        .list(Some(&prefix))
        .map_ok(|m| m.location.to_string())
        .try_collect()
        .await
        .unwrap()
}

async fn telemetry(env: &Env) {
    let mut owner = verified(env, "10.9.0.1", "server_owner", "owner@example.com").await;
    let (_server, _, server_id) = running_server(env, &mut owner).await;
    let server: uuid::Uuid = server_id.parse().unwrap();

    // A token needs a known server and the launcher's sign-in.
    let mut browser = verified(env, "10.9.0.2", "player_one", "p1@example.com").await;
    let (access, _) = launcher_tokens(env, &mut browser, "10.9.0.2").await;
    let mut launcher = Client::new(env, "10.9.0.2");
    let r = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server_id }))
        .await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    launcher.auth = Some(format!("Bearer {access}"));
    let r = launcher
        .post(
            "/api/v1/launcher/telemetry",
            json!({ "server": uuid::Uuid::new_v4() }),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "unknown_server")
    );
    let t = launcher
        .post("/api/v1/launcher/telemetry", json!({ "server": server_id }))
        .await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    let token = t.body["token"].as_str().unwrap().to_owned();
    let me = id_of(&mut browser).await;

    // Only a telemetry token sends: not the launcher's access token, not a join ticket.
    let session = uuid::Uuid::new_v4();
    let good = packed(&telemetry_batch(server, session, 0));
    let mut game = Client::new(env, "10.9.0.2");
    let r = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    game.auth = Some(format!("Bearer {access}"));
    let r = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    let ticket = launcher
        .post(
            "/api/v1/launcher/join",
            json!({ "audience": "ab".repeat(32) }),
        )
        .await;
    game.auth = Some(format!(
        "Bearer {}",
        ticket.body["ticket"].as_str().unwrap()
    ));
    let r = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::UNAUTHORIZED, "invalid_token")
    );
    game.auth = Some(format!("Bearer {token}"));

    // Accepted and buffered, once: a retried batch is answered but not kept twice.
    let r = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
    assert_eq!(r.body, json!({ "accepted": 4, "duplicate": false }));
    let telemetry = env.state.telemetry.as_ref().unwrap();
    assert_eq!(telemetry.buffered(), (1, 4));
    let r = send_batch(&mut game, good.clone(), TELEMETRY).await;
    assert_eq!(r.body["duplicate"], true);
    assert_eq!(telemetry.buffered(), (1, 4));

    // Malformed batches are refused with a reason.
    let r = send_batch(&mut game, good.clone(), "application/octet-stream").await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "bad_content_type")
    );
    let r = send_batch(&mut game, b"not zstd".to_vec(), TELEMETRY).await;
    assert_eq!((r.status, r.code()), (StatusCode::BAD_REQUEST, "bad_batch"));
    let mut bad = telemetry_batch(server, session, 1);
    bad.records.push(Record::Shot {
        t: 0,
        weapon: 1,
        origin: [0.0; 3],
        direction: [3.0, 0.0, 0.0],
    });
    let r = send_batch(&mut game, packed(&bad), TELEMETRY).await;
    assert_eq!((r.status, r.code()), (StatusCode::BAD_REQUEST, "bad_batch"));
    assert!(
        r.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("record 4: shot direction"),
        "{}",
        r.body
    );
    let r = send_batch(
        &mut game,
        packed(&telemetry_batch(uuid::Uuid::new_v4(), session, 1)),
        TELEMETRY,
    )
    .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "wrong_server")
    );
    assert_eq!(telemetry.buffered(), (1, 4));

    // Size caps: the body, and what it decompresses to.
    let r = send_batch(&mut game, vec![0; 300 * 1024], TELEMETRY).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::PAYLOAD_TOO_LARGE, "too_large")
    );

    // A file per player and server per flush, under the player's prefix.
    let flushed = telemetry.flush().await.unwrap();
    assert_eq!((flushed.files, flushed.batches, flushed.records), (1, 1, 4));
    assert_eq!(telemetry.buffered(), (0, 0));
    let files = telemetry_files(env, &me).await;
    assert_eq!(files.len(), 1, "{files:?}");
    let today = time::OffsetDateTime::now_utc().date();
    let expected = format!(
        "telemetry/v1/account={me}/date={:04}-{:02}-{:02}/{server}-",
        today.year(),
        u8::from(today.month()),
        today.day()
    );
    assert!(
        files[0].starts_with(&expected) && files[0].ends_with(".parquet"),
        "{}",
        files[0]
    );
    {
        use parquet::file::reader::{FileReader, SerializedFileReader};
        let bytes = telemetry
            .store()
            .get(&object_store::path::Path::from(files[0].as_str()))
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let reader = SerializedFileReader::new(bytes).unwrap();
        assert_eq!(reader.metadata().file_metadata().num_rows(), 4);
    }

    // Per-player rate limit (another player, with a fresh allowance).
    let (mut other_browser, mut other_game) =
        telemetry_player(env, "player_two", "10.9.0.3", &server_id).await;
    let other_session = uuid::Uuid::new_v4();
    let mut limited = None;
    for seq in 0..12 {
        let r = send_batch(
            &mut other_game,
            packed(&telemetry_batch(server, other_session, seq)),
            TELEMETRY,
        )
        .await;
        if r.status == StatusCode::TOO_MANY_REQUESTS {
            limited = Some(seq);
            break;
        }
        assert_eq!(r.status, StatusCode::ACCEPTED, "{}", r.body);
    }
    assert_eq!(limited, Some(8));
    assert_eq!(telemetry.buffered(), (8, 32));

    // Deleting an account deletes its telemetry: the buffered batches and its prefix.
    let r = browser
        .call(
            Method::DELETE,
            "/api/v1/account",
            Some(json!({ "confirm": "player_one", "password": "a long enough password" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let mut gone = false;
    for _ in 0..100 {
        if telemetry_files(env, &me).await.is_empty() {
            gone = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert!(gone, "the deleted player's telemetry is still stored");
    let other = id_of(&mut other_browser).await;
    let r = other_browser
        .call(
            Method::DELETE,
            "/api/v1/account",
            Some(json!({ "confirm": "player_two", "password": "a long enough password" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    for _ in 0..100 {
        if telemetry.buffered() == (0, 0) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    assert_eq!(telemetry.buffered(), (0, 0));
    assert_eq!(telemetry.flush().await.unwrap().files, 0);
    assert!(telemetry_files(env, &other).await.is_empty());
}

/// The bucket unreachable: batches stay in memory up to the cap, then the oldest go.
async fn telemetry_unreachable(env: &Env) {
    use romevi_portal_api::telemetry::Telemetry;
    let mut owner = verified(env, "10.9.1.1", "down_owner", "down@example.com").await;
    let (_server, _, server_id) = running_server(env, &mut owner).await;
    let server: uuid::Uuid = server_id.parse().unwrap();
    let player: uuid::Uuid = id_of(&mut owner).await.parse().unwrap();
    let down = object_store::aws::AmazonS3Builder::new()
        .with_endpoint("http://127.0.0.1:9")
        .with_allow_http(true)
        .with_bucket_name("telemetry")
        .with_region("auto")
        .with_access_key_id("id")
        .with_secret_access_key("secret")
        .with_retry(object_store::RetryConfig {
            max_retries: 0,
            retry_timeout: std::time::Duration::from_secs(1),
            ..Default::default()
        })
        .build()
        .unwrap();
    let one = telemetry_batch(server, uuid::Uuid::new_v4(), 0).cost();
    let telemetry = Telemetry::with_store(Arc::new(down), env.state.db.clone(), one * 3);
    let session = uuid::Uuid::new_v4();
    for seq in 0..2 {
        telemetry.accept(player, telemetry_batch(server, session, seq));
    }
    let flushed = telemetry.flush().await.unwrap();
    assert_eq!((flushed.files, flushed.failed), (0, 2));
    assert_eq!(telemetry.buffered(), (2, 8));
    for seq in 2..5 {
        telemetry.accept(player, telemetry_batch(server, session, seq));
    }
    // Capped at three: the two oldest were dropped.
    assert_eq!(telemetry.buffered(), (3, 12));
}

async fn telemetry_disabled(env: &Env) {
    assert!(env.state.telemetry.is_none());
    let mut game = Client::new(env, "10.9.2.1");
    game.auth = Some("Bearer whatever".into());
    let r = send_batch(&mut game, vec![1, 2, 3], TELEMETRY).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::SERVICE_UNAVAILABLE, "telemetry_disabled")
    );
}

/// A player signed in on a launcher: (browser, launcher, account id).
async fn launcher_player<'a>(
    env: &'a Env,
    name: &str,
    ip: &str,
) -> (Client<'a>, Client<'a>, String) {
    let mut browser = verified(env, ip, name, &format!("{name}@example.com")).await;
    let (access, _) = launcher_tokens(env, &mut browser, ip).await;
    let mut launcher = Client::new(env, ip);
    launcher.auth = Some(format!("Bearer {access}"));
    let id = id_of(&mut browser).await;
    (browser, launcher, id)
}

/// The launcher gets a join ticket for the server: the player's play session there starts.
async fn join_server(launcher: &mut Client<'_>, server_id: &str) {
    let r = launcher
        .post(
            "/api/v1/launcher/join",
            json!({ "audience": "ab".repeat(32), "server": server_id }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
}

async fn ask_profile(
    game: &mut Client<'_>,
    instance: uuid::Uuid,
    account: &str,
    fields: &[&str],
) -> Answer {
    game.post(
        "/api/v1/game/profiles",
        json!({ "instance_id": instance, "account": account, "fields": fields }),
    )
    .await
}

/// The stored decisions only, as for a launcher that cannot show a prompt.
async fn ask_stored(
    game: &mut Client<'_>,
    instance: uuid::Uuid,
    account: &str,
    fields: &[&str],
) -> Answer {
    game.post(
        "/api/v1/game/profiles",
        json!({ "instance_id": instance, "account": account, "fields": fields, "prompt": false }),
    )
    .await
}

async fn poll_profile(game: &mut Client<'_>, instance: uuid::Uuid, id: &str) -> Value {
    let r = game
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": instance, "ids": [id] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    r.body["requests"][0].clone()
}

async fn profile_sharing(env: &Env) {
    let mut owner = verified(env, "10.12.0.1", "share_owner", "share_owner@example.com").await;
    let (mut game, instance, server_id) = running_server(env, &mut owner).await;
    let (mut browser, mut launcher, me) = launcher_player(env, "sharer", "10.12.0.2").await;
    let (_, mut stranger, _) = launcher_player(env, "stranger", "10.12.0.3").await;

    // Not on the server yet: nothing, whatever the server claims.
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // A heartbeat that lists the player proves nothing on its own: the launcher must have joined.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    join_server(&mut launcher, &server_id).await;
    // An unknown field is refused; so is another instance's call.
    let r = ask_profile(&mut game, instance, &me, &["nickname", "password"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_field")
    );
    let r = ask_profile(&mut game, uuid::Uuid::new_v4(), &me, &["nickname"]).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "lease_lost"));

    // Undecided: the player is asked, and nothing is shared meanwhile.
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["email", "nickname", "avatar", "email"],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["profile"], json!({}));
    assert_eq!(r.body["refused"], json!(["avatar", "nickname", "email"]));
    assert_eq!(
        r.body["request"]["fields"],
        json!(["avatar", "nickname", "email"])
    );
    assert_eq!(r.body["request"]["expires_in"], 120);
    let request = r.body["request"]["id"].as_str().unwrap().to_owned();
    assert_eq!(
        poll_profile(&mut game, instance, &request).await["status"],
        "pending"
    );

    // The launcher reads it: the server's name as the portal lists it.
    let prompt = launcher
        .get(&format!("/api/v1/launcher/profile-requests/{request}"))
        .await;
    assert_eq!(prompt.status, StatusCode::OK, "{}", prompt.body);
    assert_eq!(prompt.body["server"]["name"], "My label");
    assert_eq!(prompt.body["server"]["id"], server_id.as_str());
    assert_eq!(
        prompt.body["fields"],
        json!(["avatar", "nickname", "email"])
    );
    assert_eq!(prompt.body["email_verified"], true);
    // Someone else's launcher cannot read or answer it.
    let r = stranger
        .get(&format!("/api/v1/launcher/profile-requests/{request}"))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = stranger
        .post(
            &format!("/api/v1/launcher/profile-requests/{request}"),
            json!({ "share": ["nickname"] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);

    // The player shares the nickname only; an answer counts once.
    let path = format!("/api/v1/launcher/profile-requests/{request}");
    let r = launcher.post(&path, json!({ "share": ["nickname"] })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let r = launcher.post(&path, json!({ "share": ["email"] })).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));
    let done = poll_profile(&mut game, instance, &request).await;
    assert_eq!(done["status"], "done");
    assert_eq!(done["profile"], json!({ "nickname": "sharer" }));
    assert_eq!(done["refused"], json!(["avatar", "email"]));
    // Another server's poll does not see it.
    let mut other_owner =
        verified(env, "10.12.0.4", "other_owner", "other_owner@example.com").await;
    let (mut other, other_instance, _) = running_server(env, &mut other_owner).await;
    let r = other
        .post(
            "/api/v1/game/profiles/poll",
            json!({ "instance_id": other_instance, "ids": [request] }),
        )
        .await;
    assert_eq!(r.body["requests"], json!([]));
    // ... nor ask about a player who is not on it.
    let r = ask_profile(&mut other, other_instance, &me, &["nickname"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );

    // In the same session: the stored answers, without asking again.
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["nickname", "email", "avatar", "username"],
    )
    .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["profile"], json!({ "nickname": "sharer" }));
    // `username` was never asked: it is, once.
    assert_eq!(r.body["request"]["fields"], json!(["username"]));
    let path = format!(
        "/api/v1/launcher/profile-requests/{}",
        r.body["request"]["id"].as_str().unwrap()
    );
    // Closed without an answer: nothing is stored, the undecided field is refused, and it stays
    // askable in a later session.
    let r = launcher.post(&path, json!({ "dismiss": true })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let id = path.rsplit('/').next().unwrap().to_owned();
    let done = poll_profile(&mut game, instance, &id).await;
    assert_eq!(done["refused"], json!(["avatar", "username", "email"]));
    let r = ask_profile(&mut game, instance, &me, &["username"]).await;
    assert!(r.body["request"].is_null(), "{}", r.body);

    // A new session: refused fields may be asked once more. "Don't ask again" makes every
    // field not shared `never`; the nickname stays shared.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(&mut game, instance, &me, &["avatar", "email", "nickname"]).await;
    assert_eq!(
        r.body["request"]["fields"],
        json!(["avatar", "email"]),
        "{}",
        r.body
    );
    let id = r.body["request"]["id"].as_str().unwrap().to_owned();
    let r = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{id}"),
            json!({ "share": [], "never_ask": true }),
        )
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.status, StatusCode::OK, "{}", list.body);
    assert_eq!(list.body.as_array().unwrap().len(), 1, "{}", list.body);
    assert_eq!(list.body[0]["name"], "My label");
    assert_eq!(
        list.body[0]["fields"],
        json!({ "avatar": "never", "about": "never", "email": "never", "nickname": "shared", "username": "never" })
    );
    // Never asked again, in this session or the next.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(
        &mut game,
        instance,
        &me,
        &["avatar", "email", "nickname", "about"],
    )
    .await;
    assert!(r.body["request"].is_null(), "{}", r.body);
    assert_eq!(r.body["profile"], json!({ "nickname": "sharer" }));

    // Revoking on the portal stops the answers; a server the player never decided for is not
    // there to change.
    let shares = format!("/api/v1/account/profile-shares/{server_id}");
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "nickname", "decision": "refused" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["fields"]["nickname"], "refused");
    let r = browser
        .call(
            Method::PUT,
            &format!("/api/v1/account/profile-shares/{}", uuid::Uuid::new_v4()),
            Some(json!({ "field": "nickname", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "nickname", "decision": "never" })),
        )
        .await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::BAD_REQUEST, "invalid_decision")
    );
    let r = game
        .post(
            "/api/v1/game/profiles",
            json!({ "instance_id": instance, "account": me, "fields": ["nickname"], "prompt": false }),
        )
        .await;
    assert_eq!(
        r.body,
        json!({ "profile": {}, "refused": ["nickname"], "request": null })
    );
    // Turned off, it may be asked once in this session.
    let r = ask_profile(&mut game, instance, &me, &["nickname"]).await;
    assert_eq!(
        r.body["request"]["fields"],
        json!(["nickname"]),
        "{}",
        r.body
    );

    // Undoing "Don't ask again": those fields are undecided, so askable.
    let r = browser
        .post(&format!("{shares}/ask-again"), json!({}))
        .await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    let list = browser.get("/api/v1/account/profile-shares").await;
    assert_eq!(list.body[0]["fields"], json!({ "nickname": "refused" }));
    let r = ask_profile(&mut game, instance, &me, &["about"]).await;
    assert_eq!(r.body["request"]["fields"], json!(["about"]), "{}", r.body);
    let about = r.body["request"]["id"].as_str().unwrap().to_owned();

    // Unanswered in time: settled, the undecided field refused, and the answer comes too late.
    sqlx::query(
        "UPDATE profile_requests SET expires_at = now() - interval '1 second' WHERE id = $1::uuid",
    )
    .bind(&about)
    .execute(&env.state.db)
    .await
    .unwrap();
    let done = poll_profile(&mut game, instance, &about).await;
    assert_eq!(
        (done["status"].as_str(), done["refused"].clone()),
        (Some("done"), json!(["about"]))
    );
    let r = launcher
        .post(
            &format!("/api/v1/launcher/profile-requests/{about}"),
            json!({ "share": ["about"] }),
        )
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));
    let r = launcher
        .get(&format!("/api/v1/launcher/profile-requests/{about}"))
        .await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "settled"));

    // Email only while it is verified, and an avatar as the portal's address.
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "email", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(
        r.body["profile"],
        json!({ "email": "sharer@example.com" }),
        "{}",
        r.body
    );
    sqlx::query("UPDATE users SET email_verified_at = NULL WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = ask_stored(&mut game, instance, &me, &["email"]).await;
    assert_eq!(r.body["profile"], json!({}), "{}", r.body);
    assert_eq!(r.body["refused"], json!(["email"]));
    // Unverified, it is not even put to the player.
    join_server(&mut launcher, &server_id).await;
    let r = ask_profile(&mut game, instance, &me, &["email"]).await;
    assert!(r.body["request"].is_null(), "{}", r.body);
    sqlx::query("UPDATE users SET email_verified_at = now() WHERE id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = upload_avatar(&mut browser, &jpeg(256, 256)).await;
    assert!(r.status.is_success(), "{}", r.body);
    let r = browser
        .call(
            Method::PUT,
            &shares,
            Some(json!({ "field": "avatar", "decision": "shared" })),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = game
        .post(
            "/api/v1/game/profiles",
            json!({ "instance_id": instance, "account": me, "fields": ["avatar"], "prompt": false }),
        )
        .await;
    let avatar = r.body["profile"]["avatar"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        avatar.starts_with("http") && avatar.contains(&format!("/api/v1/public/avatars/{me}/")),
        "{}",
        r.body
    );

    // Gone from the server: its heartbeats no longer list the player, and the session is old.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 0, "max_players": 8, "accounts": [] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    sqlx::query("UPDATE play_sessions SET started_at = now() - interval '10 minutes' WHERE user_id = $1::uuid")
        .bind(&me)
        .execute(&env.state.db)
        .await
        .unwrap();
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
    // Listed by its heartbeat again: on it.
    let r = game
        .post(
            "/api/v1/game/heartbeat",
            json!({ "instance_id": instance, "players": 1, "max_players": 8, "accounts": [me] }),
        )
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    // Joining another server ends being on this one.
    join_server(
        &mut launcher,
        &other_server_id(env, &other_owner_id(env, "other_owner").await).await,
    )
    .await;
    let r = ask_profile(&mut game, instance, &me, &["avatar"]).await;
    assert_eq!(
        (r.status, r.code()),
        (StatusCode::FORBIDDEN, "not_on_server")
    );
}

async fn other_owner_id(env: &Env, username: &str) -> uuid::Uuid {
    sqlx::query_scalar("SELECT id FROM users WHERE username = $1")
        .bind(username)
        .fetch_one(&env.state.db)
        .await
        .unwrap()
}

async fn other_server_id(env: &Env, owner: &uuid::Uuid) -> String {
    sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM servers WHERE owner_id = $1")
        .bind(owner)
        .fetch_one(&env.state.db)
        .await
        .unwrap()
        .to_string()
}
