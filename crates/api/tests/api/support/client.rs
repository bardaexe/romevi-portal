// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use super::*;

/// One browser (or game server): its own address and cookie jar.
pub struct Client<'a> {
    pub env: &'a Env,
    pub ip: String,
    pub cookies: Vec<(String, String)>,
    pub auth: Option<String>,
}

pub struct Answer {
    pub status: StatusCode,
    pub body: Value,
    pub headers: HeaderMap,
}

impl Answer {
    pub fn code(&self) -> &str {
        self.body["error"]["code"].as_str().unwrap_or("")
    }
}

impl<'a> Client<'a> {
    pub fn new(env: &'a Env, ip: &str) -> Self {
        Self {
            env,
            ip: ip.into(),
            cookies: Vec::new(),
            auth: None,
        }
    }

    pub async fn send(&mut self, request: Request<Body>) -> Answer {
        let response = self.env.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let headers = response.headers().clone();
        for cookie in headers.get_all("set-cookie") {
            let text = cookie.to_str().unwrap();
            let (pair, _) = text.split_once(';').unwrap_or((text, ""));
            let (key, value) = pair.split_once('=').unwrap();
            self.cookies.retain(|(name, _)| name != key);
            if !value.is_empty() && !text.contains("Max-Age=0") {
                self.cookies.push((key.into(), value.into()));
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

    pub fn request(&self, method: Method, path: &str) -> axum::http::request::Builder {
        let mut builder = Request::builder()
            .method(method)
            .uri(path)
            .header("x-real-ip", &self.ip)
            .header("x-romevi-csrf", "1");
        if !self.cookies.is_empty() {
            let jar: Vec<String> = self
                .cookies
                .iter()
                .map(|(key, value)| format!("{key}={value}"))
                .collect();
            builder = builder.header("cookie", jar.join("; "));
        }
        if let Some(auth) = &self.auth {
            builder = builder.header("authorization", auth);
        }
        builder
    }

    pub async fn call(&mut self, method: Method, path: &str, body: Option<Value>) -> Answer {
        let builder = self.request(method, path);
        let request = match body {
            Some(cookie) => builder
                .header("content-type", "application/json")
                .body(Body::from(cookie.to_string()))
                .unwrap(),
            None => builder.body(Body::empty()).unwrap(),
        };
        self.send(request).await
    }

    pub async fn get(&mut self, path: &str) -> Answer {
        self.call(Method::GET, path, None).await
    }

    pub async fn post(&mut self, path: &str, body: Value) -> Answer {
        self.call(Method::POST, path, Some(body)).await
    }

    /// A form-encoded POST, as OAuth clients send to the token and revocation endpoints.
    pub async fn form(&mut self, path: &str, pairs: &[(&str, &str)]) -> Answer {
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

pub fn last_link(env: &Env, to: &str) -> String {
    let mail = env.mail.lock().unwrap();
    let found = mail
        .iter()
        .rev()
        .find(|mail| mail.to == to)
        .expect("an email was sent");
    let start = found.body.find("token=").unwrap() + "token=".len();
    found.body[start..]
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned()
}

pub async fn register<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut client = Client::new(env, ip);
    let answer = client
        .post(
            "/api/v1/auth/register",
            json!({ "username": username, "email": email, "nickname": username, "password": "a long enough password", "adult": true }),
        )
        .await;
    assert_eq!(answer.status, StatusCode::CREATED, "{}", answer.body);
    client
}

/// Confirms the session with the password `register` gives.
pub async fn confirmed(client: &mut Client<'_>) {
    let body = json!({ "password": "a long enough password" });
    let answer = client.post("/api/v1/account/confirm", body).await;
    assert_eq!(answer.status, StatusCode::OK, "{}", answer.body);
}

pub async fn verified<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut client = register(env, ip, username, email).await;
    let token = last_link(env, email);
    let answer = client
        .post("/api/v1/auth/email/verify", json!({ "token": token }))
        .await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT, "{}", answer.body);
    client
}
