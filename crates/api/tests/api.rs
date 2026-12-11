//! End-to-end tests of the API against a real PostgreSQL (downloaded and started by
//! `postgresql_embedded`), one fresh database per scenario. Requests go through the full router
//! (middleware included) without a network socket.

#![allow(clippy::unwrap_used)]

use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::Router;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use http_body_util::BodyExt;
use romevi_portal_api::config::Config;
use romevi_portal_api::mail::{Mail, Mailer};
use romevi_portal_api::state::AppState;
use postgresql_embedded::PostgreSQL;
use serde_json::{json, Value};
use tower::ServiceExt;

struct Env {
    app: Router,
    state: AppState,
    mail: Arc<Mutex<Vec<Mail>>>,
}

async fn env(pg: &PostgreSQL, name: &str) -> Env {
    pg.create_database(name).await.unwrap();
    let mut config = Config::for_tests(pg.settings().url(name));
    config.client_ip_header = Some("x-real-ip".into());
    let db = sqlx::PgPool::connect(&config.database_url).await.unwrap();
    romevi_portal_api::MIGRATOR.run(&db).await.unwrap();
    let mail = Arc::new(Mutex::new(Vec::new()));
    let state = AppState::with(config, db, Mailer::Memory(mail.clone())).await.unwrap();
    Env { app: romevi_portal_api::router(state.clone()), state, mail }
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
        Self { env, ip: ip.into(), cookies: Vec::new(), auth: None }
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
        Answer { status, body, headers }
    }

    fn request(&self, method: Method, path: &str) -> axum::http::request::Builder {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header("x-real-ip", &self.ip)
            .header("x-romevi-csrf", "1");
        if !self.cookies.is_empty() {
            let jar: Vec<String> = self.cookies.iter().map(|(k, v)| format!("{k}={v}")).collect();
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
            Some(v) => b.header("content-type", "application/json").body(Body::from(v.to_string())).unwrap(),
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
}

fn last_link(env: &Env, to: &str) -> String {
    let mail = env.mail.lock().unwrap();
    let m = mail.iter().rev().find(|m| m.to == to).expect("an email was sent");
    let start = m.body.find("token=").unwrap() + "token=".len();
    m.body[start..].split_whitespace().next().unwrap().to_owned()
}

async fn register<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut c = Client::new(env, ip);
    let a = c
        .post(
            "/api/v1/auth/register",
            json!({ "username": username, "email": email, "nickname": username, "password": "a long enough password" }),
        )
        .await;
    assert_eq!(a.status, StatusCode::CREATED, "{}", a.body);
    c
}

async fn verified<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut c = register(env, ip, username, email).await;
    let token = last_link(env, email);
    let a = c.post("/api/v1/auth/email/verify", json!({ "token": token })).await;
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

    accounts(&env(&pg, "accounts").await).await;
    email_and_password_reset(&env(&pg, "reset").await).await;
    cross_site_requests_are_refused(&env(&pg, "csrf").await).await;
    servers_and_licenses(&env(&pg, "servers").await).await;
    assets_reach_only_their_servers(&env(&pg, "assets").await).await;
    support_and_admin(&env(&pg, "support").await).await;
    downloads(&env(&pg, "downloads").await).await;
    launcher_and_bench(&env(&pg, "bench").await).await;

    pg.stop().await.unwrap();
}

async fn accounts(env: &Env) {
    let mut a = register(env, "10.0.0.1", "dorb1201", "first@example.com").await;
    let me = a.get("/api/v1/auth/me").await;
    assert_eq!(me.body["user"]["username"], "dorb1201");
    assert_eq!(me.body["user"]["email_verified_at"], Value::Null);

    // Username and email are each unique on their own, case-insensitively.
    let mut b = Client::new(env, "10.0.0.2");
    let body = |u: &str, e: &str| json!({ "username": u, "email": e, "nickname": "x", "password": "a long enough password" });
    let r = b.post("/api/v1/auth/register", body("DORB1201", "other@example.com")).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "username_taken"));
    let r = b.post("/api/v1/auth/register", body("someone_else", "FIRST@example.com")).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "email_taken"));

    // The availability check (bloom filter, confirmed in the database).
    let r = b.get("/api/v1/auth/availability?username=Dorb1201&email=first@example.com").await;
    assert_eq!(r.body, json!({ "username": false, "email": false }));
    let r = b.get("/api/v1/auth/availability?username=free_name&email=free@example.com").await;
    assert_eq!(r.body, json!({ "username": true, "email": true }));

    // Sign out, then in with the username or the email; wrong passwords are refused.
    assert_eq!(a.post("/api/v1/auth/logout", json!({})).await.status, StatusCode::NO_CONTENT);
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = a.post("/api/v1/auth/login", json!({ "login": "dorb1201", "password": "wrong password!" })).await;
    assert_eq!((r.status, r.code()), (StatusCode::UNAUTHORIZED, "invalid_credentials"));
    let r = a.post("/api/v1/auth/login", json!({ "login": "nobody", "password": "wrong password!" })).await;
    assert_eq!((r.status, r.code()), (StatusCode::UNAUTHORIZED, "invalid_credentials"));
    let r = a.post("/api/v1/auth/login", json!({ "login": "First@Example.com", "password": "a long enough password" })).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"]["username"], "dorb1201");

    // Sessions: list, and the cookie is HttpOnly + Secure + __Host-.
    let s = a.get("/api/v1/account/sessions").await;
    assert_eq!(s.body.as_array().unwrap().iter().filter(|x| x["current"] == true).count(), 1);
    let cookie = r.headers.get("set-cookie").unwrap().to_str().unwrap();
    assert!(cookie.starts_with("__Host-romevi_session=") && cookie.contains("HttpOnly") && cookie.contains("Secure"));

    // Weak passwords and bad names are refused.
    let r = b.post("/api/v1/auth/register", json!({ "username": "ab", "email": "x@example.com", "nickname": "x", "password": "a long enough password" })).await;
    assert_eq!(r.code(), "invalid_username");
    let r = b.post("/api/v1/auth/register", json!({ "username": "newuser", "email": "x@example.com", "nickname": "x", "password": "short" })).await;
    assert_eq!(r.code(), "weak_password");
}

async fn email_and_password_reset(env: &Env) {
    let mut a = register(env, "10.0.1.1", "resetme", "reset@example.com").await;
    let token = last_link(env, "reset@example.com");
    assert_eq!(a.post("/api/v1/auth/email/verify", json!({ "token": token })).await.status, StatusCode::NO_CONTENT);
    // Single use.
    assert_eq!(a.post("/api/v1/auth/email/verify", json!({ "token": token })).await.code(), "invalid_token");
    assert!(a.get("/api/v1/auth/me").await.body["user"]["email_verified_at"].is_string());

    let mut other = Client::new(env, "10.0.1.2");
    // Unknown addresses look the same as known ones.
    assert_eq!(other.post("/api/v1/auth/password/forgot", json!({ "email": "nobody@example.com" })).await.status, StatusCode::NO_CONTENT);
    assert_eq!(other.post("/api/v1/auth/password/forgot", json!({ "email": "reset@example.com" })).await.status, StatusCode::NO_CONTENT);
    let token = last_link(env, "reset@example.com");
    let r = other.post("/api/v1/auth/password/reset", json!({ "token": token, "password": "a brand new password" })).await;
    assert_eq!(r.status, StatusCode::NO_CONTENT, "{}", r.body);
    // Every session ended.
    assert_eq!(a.get("/api/v1/auth/me").await.body["user"], Value::Null);
    let r = other.post("/api/v1/auth/login", json!({ "login": "resetme", "password": "a brand new password" })).await;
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

async fn servers_and_licenses(env: &Env) {
    let mut unverified = register(env, "10.0.3.1", "unverified", "unverified@example.com").await;
    let r = unverified.post("/api/v1/servers", json!({ "name": "Nope" })).await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);

    let mut owner = verified(env, "10.0.3.2", "owner", "owner@example.com").await;
    let r = owner.post("/api/v1/servers", json!({ "name": "Leonida RP", "tags": ["RP", "economy"] })).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let key = r.body["license_key"].as_str().unwrap().to_owned();
    let server_id = r.body["server"]["id"].as_str().unwrap().to_owned();
    assert!(key.starts_with("romevi_sk_"));
    assert_eq!(r.body["server"]["online"], false);
    // The free plan allows one server.
    let r = owner.post("/api/v1/servers", json!({ "name": "Second" })).await;
    assert_eq!((r.status, r.code()), (StatusCode::PAYMENT_REQUIRED, "plan_limit"));

    // The game server starts a session; a second copy with the same key is refused.
    let mut game = Client::new(env, "203.0.113.7");
    game.auth = Some(format!("License {key}"));
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    let session = |id: uuid::Uuid| json!({ "instance_id": id, "port": 30120, "hostname": "Leonida RP", "game_mode": "roleplay", "version": "1.0.0", "max_players": 500 });
    let r = game.post("/api/v1/game/session", session(first)).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(r.body["max_players"], 32, "capped by the free plan");
    let r = game.post("/api/v1/game/session", session(second)).await;
    assert_eq!((r.status, r.code()), (StatusCode::CONFLICT, "license_in_use"));
    // The same instance may start again (a restart of its own session).
    assert_eq!(game.post("/api/v1/game/session", session(first)).await.status, StatusCode::OK);

    let r = game.post("/api/v1/game/heartbeat", json!({ "instance_id": first, "players": 12, "max_players": 32 })).await;
    assert_eq!(r.status, StatusCode::OK);
    let r = game.post("/api/v1/game/heartbeat", json!({ "instance_id": second, "players": 1 })).await;
    assert_eq!(r.code(), "lease_lost");

    // Listed publicly, at the address the request came from.
    let mut anyone = Client::new(env, "10.0.3.9");
    let list = anyone.get("/api/v1/public/servers").await;
    assert_eq!(list.body["total"], 1);
    let entry = &list.body["servers"][0];
    assert_eq!((entry["address"].as_str(), entry["port"].as_i64(), entry["players"].as_i64()), (Some("203.0.113.7"), Some(30120), Some(12)));
    assert_eq!(entry["tags"], json!(["rp", "economy"]));
    assert!(list.headers.get("cache-control").unwrap().to_str().unwrap().contains("max-age"));
    assert_eq!(anyone.get("/api/v1/public/servers?q=nomatch").await.body["total"], 0);
    let mine = owner.get(&format!("/api/v1/servers/{server_id}")).await;
    assert_eq!((mine.body["online"].as_bool(), mine.body["players"].as_i64()), (Some(true), Some(12)));

    // A clean stop frees the key at once.
    assert_eq!(game.post("/api/v1/game/release", json!({ "instance_id": first })).await.status, StatusCode::NO_CONTENT);
    assert_eq!(game.post("/api/v1/game/session", session(second)).await.status, StatusCode::OK);

    // Unlisting hides it; rotating the key cuts the running server off.
    let r = owner.call(Method::PATCH, &format!("/api/v1/servers/{server_id}"), Some(json!({ "listed": false }))).await;
    assert_eq!(r.status, StatusCode::OK);
    assert_eq!(anyone.get("/api/v1/public/servers").await.body["total"], 0);
    let r = owner.post(&format!("/api/v1/servers/{server_id}/license"), json!({})).await;
    let new_key = r.body["license_key"].as_str().unwrap().to_owned();
    assert_ne!(new_key, key);
    let r = game.post("/api/v1/game/heartbeat", json!({ "instance_id": second })).await;
    assert_eq!((r.status, r.code()), (StatusCode::UNAUTHORIZED, "license_invalid"));
    game.auth = Some(format!("License {new_key}"));
    assert_eq!(game.post("/api/v1/game/heartbeat", json!({ "instance_id": second })).await.code(), "lease_lost");

    // Another user cannot see or touch it.
    let mut stranger = verified(env, "10.0.3.3", "stranger", "stranger@example.com").await;
    assert_eq!(stranger.get(&format!("/api/v1/servers/{server_id}")).await.status, StatusCode::NOT_FOUND);
    let r = stranger.call(Method::DELETE, &format!("/api/v1/servers/{server_id}"), None).await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
}

fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
    let mut w = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, body) in files {
        w.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        w.write_all(body.as_bytes()).unwrap();
    }
    w.finish().unwrap().into_inner()
}

async fn assets_reach_only_their_servers(env: &Env) {
    let mut owner = verified(env, "10.0.4.1", "scripter", "scripter@example.com").await;
    let server = owner.post("/api/v1/servers", json!({ "name": "Mine" })).await;
    let key = server.body["license_key"].as_str().unwrap().to_owned();
    let server_id = server.body["server"]["id"].as_str().unwrap().to_owned();
    let asset = owner.post("/api/v1/assets", json!({ "name": "bank-heist", "description": "Heists" })).await;
    assert_eq!(asset.status, StatusCode::CREATED, "{}", asset.body);
    let asset_id = asset.body["id"].as_str().unwrap().to_owned();

    let package = zip_of(&[
        ("bank-heist/manifest.lua", "fx_version 'cerulean'\nserver_script 'server.lua'\n"),
        ("bank-heist/server.lua", "local vaultCode = 'top secret 4471' print(vaultCode)"),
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
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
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
    game.post("/api/v1/game/session", json!({ "instance_id": instance, "port": 30120 })).await;
    let list = game.send(game.request(Method::GET, "/api/v1/game/assets").header("x-romevi-instance", instance.to_string()).body(Body::empty()).unwrap()).await;
    assert_eq!(list.body, json!([]));

    let r = owner.call(Method::PUT, &format!("/api/v1/assets/{asset_id}/servers"), Some(json!({ "server_ids": [server_id] }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let list = game.send(game.request(Method::GET, "/api/v1/game/assets").header("x-romevi-instance", instance.to_string()).body(Body::empty()).unwrap()).await;
    assert_eq!(list.body[0]["version_id"], version_id.as_str());

    // The key, sealed to a key pair the server just made; then the package.
    let secret = x25519_dalek::StaticSecret::random_from_rng(rand::rngs::OsRng);
    let public = x25519_dalek::PublicKey::from(&secret);
    let r = game
        .post(&format!("/api/v1/game/assets/{version_id}/key"), json!({ "instance_id": instance, "public_key": STANDARD.encode(public.as_bytes()) }))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let sealed = STANDARD.decode(r.body["sealed_key"].as_str().unwrap()).unwrap();
    let vid: uuid::Uuid = version_id.parse().unwrap();
    let data_key = romevi_portal_api::crypto::open_from(&secret.to_bytes(), &sealed, romevi_portal_api::routes::game::key_context(vid).as_bytes()).unwrap();
    let response = env
        .app
        .clone()
        .oneshot(game.request(Method::GET, &format!("/api/v1/game/assets/{version_id}/package")).header("x-romevi-instance", instance.to_string()).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let encrypted = response.into_body().collect().await.unwrap().to_bytes();
    assert!(!encrypted.windows(10).any(|w| w == b"top secret"));
    let key: [u8; 32] = data_key.as_slice().try_into().unwrap();
    let plain = romevi_portal_api::crypto::open(&key, &encrypted, romevi_portal_api::routes::game::package_context(vid).as_bytes()).unwrap();
    assert_eq!(hex::encode(romevi_portal_api::crypto::sha256(&plain)), list.body[0]["sha256"].as_str().unwrap());
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(plain.to_vec())).unwrap();
    let mut server_lua = String::new();
    std::io::Read::read_to_string(&mut zip.by_name("server.lua").unwrap(), &mut server_lua).unwrap();
    assert!(!server_lua.contains("vaultCode") && !server_lua.contains("top secret"));

    // Another user's license gets none of it, even knowing the version id.
    let mut other = verified(env, "10.0.4.2", "otherdev", "otherdev@example.com").await;
    let other_key = other.post("/api/v1/servers", json!({ "name": "Theirs" })).await.body["license_key"].as_str().unwrap().to_owned();
    let mut thief = Client::new(env, "198.51.100.5");
    thief.auth = Some(format!("License {other_key}"));
    let thief_instance = uuid::Uuid::new_v4();
    thief.post("/api/v1/game/session", json!({ "instance_id": thief_instance, "port": 30120 })).await;
    let r = thief
        .post(&format!("/api/v1/game/assets/{version_id}/key"), json!({ "instance_id": thief_instance, "public_key": STANDARD.encode(public.as_bytes()) }))
        .await;
    assert_eq!(r.status, StatusCode::NOT_FOUND);
    // And they cannot assign servers they do not own.
    let r = other.post("/api/v1/assets", json!({ "name": "x" })).await;
    let theirs = r.body["id"].as_str().unwrap().to_owned();
    let r = other.call(Method::PUT, &format!("/api/v1/assets/{theirs}/servers"), Some(json!({ "server_ids": [server_id] }))).await;
    assert_eq!(r.code(), "invalid_servers");

    // A bad package is refused with the reason.
    let bad = zip_of(&[("manifest.lua", ""), ("broken.lua", "local = 1")]);
    let mut body = format!("--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"b.zip\"\r\n\r\n").into_bytes();
    body.extend(&bad);
    body.extend(format!("\r\n--{boundary}--\r\n").as_bytes());
    let request = owner
        .request(Method::POST, &format!("/api/v1/assets/{asset_id}/versions"))
        .header("content-type", format!("multipart/form-data; boundary={boundary}"))
        .body(Body::from(body))
        .unwrap();
    let r = owner.send(request).await;
    assert_eq!(r.code(), "invalid_package");
    assert!(r.body["error"]["message"].as_str().unwrap().contains("broken.lua"));
}

async fn support_and_admin(env: &Env) {
    let mut user = verified(env, "10.0.5.1", "needshelp", "help@example.com").await;
    let t = user.post("/api/v1/support/tickets", json!({ "subject": "Server not listed", "category": "server", "body": "Help please" })).await;
    assert_eq!(t.status, StatusCode::CREATED, "{}", t.body);
    let ticket = t.body["id"].as_str().unwrap().to_owned();

    let mut staff = verified(env, "10.0.5.2", "helper", "helper@example.com").await;
    assert_eq!(staff.get("/api/v1/support/staff/tickets").await.status, StatusCode::FORBIDDEN);
    assert_eq!(staff.get(&format!("/api/v1/support/tickets/{ticket}")).await.status, StatusCode::NOT_FOUND);
    sqlx::query("UPDATE users SET roles = '{support}' WHERE username = 'helper'").execute(&env.state.db).await.unwrap();
    assert_eq!(staff.get("/api/v1/support/staff/tickets").await.body.as_array().unwrap().len(), 1);
    let r = staff.post(&format!("/api/v1/support/tickets/{ticket}/messages"), json!({ "body": "On it." })).await;
    assert_eq!(r.body["status"], "answered");
    let seen = user.get(&format!("/api/v1/support/tickets/{ticket}")).await;
    assert_eq!(seen.body["messages"][1]["staff"], true);
    assert_eq!(seen.body["messages"][1]["author"], Value::Null, "staff names stay private");

    // Admin: only for admins; plan changes take effect.
    assert_eq!(staff.get("/api/v1/admin/users").await.status, StatusCode::FORBIDDEN);
    sqlx::query("UPDATE users SET roles = '{admin}' WHERE username = 'helper'").execute(&env.state.db).await.unwrap();
    let r = staff
        .call(Method::PUT, "/api/v1/admin/plans/pro", Some(json!({ "name": "Pro", "max_servers": 5, "max_assets": 50, "max_slots": 128, "price_cents": 999 })))
        .await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    let users = staff.get("/api/v1/admin/users?q=needs").await;
    let uid = users.body[0]["id"].as_str().unwrap().to_owned();
    let r = staff.call(Method::PATCH, &format!("/api/v1/admin/users/{uid}"), Some(json!({ "plan_id": "pro" }))).await;
    assert_eq!(r.status, StatusCode::OK, "{}", r.body);
    assert_eq!(user.get("/api/v1/subscription").await.body["plan"]["max_servers"], 5);
    let plans = user.get("/api/v1/plans").await;
    assert_eq!(plans.body.as_array().unwrap().len(), 2);
    // Disabling ends their sessions.
    staff.call(Method::PATCH, &format!("/api/v1/admin/users/{uid}"), Some(json!({ "disabled": true }))).await;
    assert_eq!(user.get("/api/v1/auth/me").await.body["user"], Value::Null);
}

async fn downloads(env: &Env) {
    env.state.storage.put("releases/launcher/release/1.0.0/ROME-VI-Setup.exe", b"binary".to_vec()).await.unwrap();
    env.state.storage.put("releases/build/dev/0.1.0/build.zip", b"dev build".to_vec()).await.unwrap();
    let mut tool = Client::new(env, "10.0.6.1");
    let release = |product: &str, channel: &str, version: &str, file: &str, key: &str| {
        json!({ "product": product, "channel": channel, "version": version, "file_name": file, "storage_key": key, "size": 6, "sha256": "00".repeat(32) })
    };
    let r = tool.post("/api/v1/releases", release("launcher", "release", "1.0.0", "ROME-VI-Setup.exe", "releases/launcher/release/1.0.0/ROME-VI-Setup.exe")).await;
    assert_eq!(r.status, StatusCode::UNAUTHORIZED);
    tool.auth = Some("Bearer release-token-for-tests".into());
    let r = tool.post("/api/v1/releases", release("launcher", "release", "1.0.0", "ROME-VI-Setup.exe", "releases/launcher/release/1.0.0/ROME-VI-Setup.exe")).await;
    assert_eq!(r.status, StatusCode::CREATED, "{}", r.body);
    let launcher = r.body["id"].as_str().unwrap().to_owned();
    tool.post("/api/v1/releases", release("build", "dev", "0.1.0", "build.zip", "releases/build/dev/0.1.0/build.zip")).await;
    let r = tool.post("/api/v1/releases", release("build", "beta", "0.1.0", "x.zip", "releases/missing")).await;
    assert_eq!(r.code(), "missing_file");

    // The dev channel only shows to developers.
    let mut anyone = Client::new(env, "10.0.6.2");
    assert_eq!(anyone.get("/api/v1/downloads").await.body.as_array().unwrap().len(), 1);
    let mut dev = verified(env, "10.0.6.3", "developer1", "dev@example.com").await;
    sqlx::query("UPDATE users SET roles = '{developer}' WHERE username = 'developer1'").execute(&env.state.db).await.unwrap();
    assert_eq!(dev.get("/api/v1/downloads").await.body.as_array().unwrap().len(), 2);

    let link = anyone.get(&format!("/api/v1/downloads/{launcher}")).await;
    let url = link.body["url"].as_str().unwrap().to_owned();
    let response = env.app.clone().oneshot(anyone.request(Method::GET, &url).body(Body::empty()).unwrap()).await.unwrap();
    assert!(response.headers().get("content-disposition").unwrap().to_str().unwrap().contains("ROME-VI-Setup.exe"));
    assert_eq!(&response.into_body().collect().await.unwrap().to_bytes()[..], b"binary");
}

/// Signs `browser`'s account in to a launcher the way the launcher does (PKCE over loopback)
/// and returns the launcher's token.
async fn launcher_token(env: &Env, browser: &mut Client<'_>, ip: &str) -> String {
    let verifier = format!("v{}", "0123456789".repeat(5));
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(romevi_portal_api::crypto::sha256(verifier.as_bytes()));
    let redirect = "http://127.0.0.1:53682/callback";
    let a = browser.post("/api/v1/launcher/authorize", json!({ "challenge": challenge, "redirect": redirect, "state": "state-0123456789" })).await;
    assert_eq!(a.status, StatusCode::OK, "{}", a.body);
    let back = url::Url::parse(a.body["redirect"].as_str().unwrap()).unwrap();
    assert!(back.as_str().starts_with(redirect));
    let pairs: std::collections::HashMap<_, _> = back.query_pairs().into_owned().collect();
    assert_eq!(pairs["state"], "state-0123456789");
    let mut launcher = Client::new(env, ip);
    let t = launcher
        .post("/api/v1/launcher/token", json!({ "code": pairs["code"], "verifier": verifier, "redirect": redirect, "device": "Test PC" }))
        .await;
    assert_eq!(t.status, StatusCode::OK, "{}", t.body);
    // A code works once.
    let again = launcher.post("/api/v1/launcher/token", json!({ "code": pairs["code"], "verifier": verifier, "redirect": redirect })).await;
    assert_eq!(again.code(), "invalid_grant");
    t.body["token"].as_str().unwrap().to_owned()
}

fn bench_fixture(name: &str) -> Value {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bench/valid").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

async fn launcher_and_bench(env: &Env) {
    let mut browser = verified(env, "10.0.9.1", "benchy", "benchy@example.com").await;

    // Only a loopback address can receive a code, and a wrong verifier gets nothing.
    let bad = browser
        .post("/api/v1/launcher/authorize", json!({ "challenge": "c".repeat(43), "redirect": "https://evil.example/callback", "state": "state-0123456789" }))
        .await;
    assert_eq!(bad.code(), "invalid_redirect");
    let a = browser
        .post("/api/v1/launcher/authorize", json!({ "challenge": "c".repeat(43), "redirect": "http://127.0.0.1:50000/callback", "state": "state-0123456789" }))
        .await;
    let back = url::Url::parse(a.body["redirect"].as_str().unwrap()).unwrap();
    let code = back.query_pairs().find(|(k, _)| k == "code").unwrap().1.into_owned();
    let mut stranger = Client::new(env, "10.0.9.9");
    let stolen = stranger
        .post("/api/v1/launcher/token", json!({ "code": code, "verifier": "x".repeat(43), "redirect": "http://127.0.0.1:50000/callback" }))
        .await;
    assert_eq!(stolen.code(), "invalid_grant");

    let token = launcher_token(env, &mut browser, "10.0.9.1").await;
    let mut launcher = Client::new(env, "10.0.9.1");
    launcher.auth = Some(format!("Bearer {token}"));
    let me = launcher.get("/api/v1/launcher/me").await;
    assert_eq!(me.body["username"], "benchy");
    assert_eq!(me.body["trusted"], true);
    // The launcher's token is not a browser session.
    assert_eq!(launcher.get("/api/v1/auth/me").await.body["user"], Value::Null);
    assert_eq!(launcher.call(Method::DELETE, "/api/v1/account", None).await.status, StatusCode::UNAUTHORIZED);
    let signins = browser.get("/api/v1/launcher/signins").await;
    assert_eq!(signins.body[0]["device"], "Test PC");

    // A new account cannot share yet.
    let payload = bench_fixture("limits.json");
    let early = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!((early.status, early.code()), (StatusCode::FORBIDDEN, "account-age"));
    sqlx::query("UPDATE users SET created_at = now() - interval '8 days'").execute(&env.state.db).await.unwrap();

    let ok = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!(ok.status, StatusCode::CREATED, "{}", ok.body);
    assert_eq!(ok.body["row"]["level"], "none");
    assert_eq!(ok.body["replaced"], false);
    // The same setup again replaces it.
    let again = launcher.post("/api/v1/bench", payload.clone()).await;
    assert_eq!(again.body["replaced"], true);

    let mut broken = payload.clone();
    broken["fps"]["bands"] = json!([90, 0, 0, 0, 0, 0]);
    assert_eq!(launcher.post("/api/v1/bench", broken).await.code(), "bands-sum");
    let mut dev = payload.clone();
    dev["ch"] = "dev".into();
    assert_eq!(launcher.post("/api/v1/bench", dev).await.code(), "channel");
    // Without a launcher token nothing is taken, even with a browser session.
    assert_eq!(browser.post("/api/v1/bench", payload.clone()).await.status, StatusCode::UNAUTHORIZED);

    // Someone else's identical readings are refused.
    let mut other = verified(env, "10.0.9.2", "copycat", "copycat@example.com").await;
    sqlx::query("UPDATE users SET created_at = now() - interval '8 days'").execute(&env.state.db).await.unwrap();
    let other_token = launcher_token(env, &mut other, "10.0.9.2").await;
    let mut copycat = Client::new(env, "10.0.9.2");
    copycat.auth = Some(format!("Bearer {other_token}"));
    assert_eq!(copycat.post("/api/v1/bench", payload.clone()).await.code(), "duplicate");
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
    let etag = agg.headers.get("etag").unwrap().to_str().unwrap().to_owned();
    let request = anyone.request(Method::GET, "/api/v1/bench/aggregate").header("if-none-match", etag).body(Body::empty()).unwrap();
    assert_eq!(anyone.send(request).await.status, StatusCode::NOT_MODIFIED);

    // A player removes what they shared; signing out ends the token.
    assert_eq!(launcher.get("/api/v1/bench/mine").await.body.as_array().unwrap().len(), 1);
    assert_eq!(launcher.call(Method::DELETE, "/api/v1/bench/mine", None).await.body["removed"], 1);
    assert_eq!(launcher.call(Method::POST, "/api/v1/launcher/logout", None).await.status, StatusCode::NO_CONTENT);
    assert_eq!(launcher.get("/api/v1/launcher/me").await.status, StatusCode::UNAUTHORIZED);
    // Changing the password signs every launcher out.
    let r = other
        .post("/api/v1/account/password", json!({ "current_password": "a long enough password", "new_password": "another long password" }))
        .await;
    assert!(r.status.is_success(), "{}", r.body);
    assert_eq!(copycat.get("/api/v1/launcher/me").await.status, StatusCode::UNAUTHORIZED);
}
