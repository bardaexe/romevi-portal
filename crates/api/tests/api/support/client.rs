// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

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

    pub fn request(&self, method: Method, path: &str) -> axum::http::request::Builder {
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

    pub async fn call(&mut self, method: Method, path: &str, body: Option<Value>) -> Answer {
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

pub async fn register<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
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

pub async fn verified<'a>(env: &'a Env, ip: &str, username: &str, email: &str) -> Client<'a> {
    let mut c = register(env, ip, username, email).await;
    let token = last_link(env, email);
    let a = c
        .post("/api/v1/auth/email/verify", json!({ "token": token }))
        .await;
    assert_eq!(a.status, StatusCode::NO_CONTENT, "{}", a.body);
    c
}
