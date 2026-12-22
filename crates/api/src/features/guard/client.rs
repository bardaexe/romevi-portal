// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Talking to the guard service.

use std::time::Duration;

use axum::http::{Method, StatusCode};
use serde_json::Value;
use zeroize::Zeroizing;

use crate::platform::config::GuardConfig;
use crate::platform::error::{ApiError, ApiResult};
use crate::state::AppState;

/// How long the service may take: a join waits for it.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Headers naming the staff member behind a request.
pub type Headers = Vec<(&'static str, String)>;

pub struct Guard {
    http: reqwest::Client,
    url: String,
    credential: Zeroizing<String>,
}

/// Why the service gave no answer.
pub enum Failure {
    /// Down, too slow, or not taking the portal's credential.
    Unavailable,
    /// It refused: status, code and message, which are for the caller.
    Refused(StatusCode, String, String),
}

impl From<Failure> for ApiError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Unavailable => unavailable(),
            Failure::Refused(status, code, message) => Self::Passed(status, code, message, None),
        }
    }
}

pub fn unavailable() -> ApiError {
    ApiError::Disabled(
        "guard_unavailable",
        "the anti-cheat service is not available, try again later".into(),
    )
}

/// The configured service; 503 `guard_unavailable` without one.
pub fn configured(state: &AppState) -> ApiResult<&Guard> {
    state.guard.as_ref().ok_or_else(unavailable)
}

impl Guard {
    pub fn new(config: &GuardConfig) -> anyhow::Result<Self> {
        Ok(Self {
            http: reqwest::Client::builder()
                .timeout(TIMEOUT)
                .redirect(reqwest::redirect::Policy::none())
                .no_proxy()
                .build()?,
            url: config.url.clone(),
            credential: config.credential.clone(),
        })
    }

    pub async fn get(&self, path: &str) -> Result<Value, Failure> {
        self.send(Method::GET, path, Vec::new(), None).await
    }

    pub async fn post(&self, path: &str, body: &Value) -> Result<Value, Failure> {
        self.send(Method::POST, path, Vec::new(), Some(body)).await
    }

    /// One request to `/v1{path}`. An answer without a body is null.
    pub async fn send(
        &self,
        method: Method,
        path: &str,
        headers: Headers,
        body: Option<&Value>,
    ) -> Result<Value, Failure> {
        let mut request = self
            .http
            .request(method, format!("{}/v1{path}", self.url))
            .bearer_auth(self.credential.as_str());
        for (name, value) in headers {
            request = request.header(name, value);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|error| {
            tracing::warn!(error = %error.without_url(), "the guard service did not answer");
            Failure::Unavailable
        })?;
        let status = response.status();
        let bytes = response.bytes().await.map_err(|_| Failure::Unavailable)?;
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if status.is_success() {
            return Ok(body);
        }
        // Not the caller's fault: the service failed, or the credential is wrong.
        if !status.is_client_error() || status == StatusCode::UNAUTHORIZED {
            tracing::error!(%status, "the guard service failed");
            return Err(Failure::Unavailable);
        }
        let text = |field: &str| {
            body["error"][field]
                .as_str()
                .unwrap_or("refused")
                .to_owned()
        };
        Err(Failure::Refused(status, text("code"), text("message")))
    }
}
