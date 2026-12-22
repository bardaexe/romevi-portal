// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Errors as the API answers them: `{"error": {"code": "...", "message": "..."}}` with a fitting
//! status. Internal failures are logged with detail and answered without any.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{1}")]
    BadRequest(&'static str, String),
    #[error("sign in first")]
    Unauthorized,
    /// A failed sign-in or a bad credential (401 with a specific code).
    #[error("{1}")]
    Denied(&'static str, String),
    #[error("{0}")]
    Forbidden(&'static str),
    /// Refused for a reason the client acts on (403 with a specific code).
    #[error("{1}")]
    Refused(&'static str, String),
    #[error("not found")]
    NotFound,
    #[error("{1}")]
    Conflict(&'static str, String),
    #[error("too many requests, try again shortly")]
    RateLimited,
    #[error("the request is too large")]
    TooLarge,
    #[error("{0} is not configured")]
    Unavailable(&'static str),
    /// What the guard service answered, or a ban, passed on: status, code, message, and the ban's
    /// `notice` when there is one.
    #[error("{2}")]
    Passed(StatusCode, String, String, Option<serde_json::Value>),
    /// A feature turned off on this portal (503 with a specific code).
    #[error("{1}")]
    Disabled(&'static str, String),
    #[error("internal error")]
    Internal(#[from] anyhow::Error),
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn bad(code: &'static str, message: impl Into<String>) -> Self {
        Self::BadRequest(code, message.into())
    }

    pub fn denied(code: &'static str, message: impl Into<String>) -> Self {
        Self::Denied(code, message.into())
    }

    pub fn refused(code: &'static str, message: impl Into<String>) -> Self {
        Self::Refused(code, message.into())
    }

    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::Conflict(code, message.into())
    }

    fn parts(&self) -> (StatusCode, &str) {
        match self {
            Self::BadRequest(code, _) => (StatusCode::BAD_REQUEST, code),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Denied(code, _) => (StatusCode::UNAUTHORIZED, code),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Refused(code, _) => (StatusCode::FORBIDDEN, code),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict(code, _) => (StatusCode::CONFLICT, code),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            Self::TooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "too_large"),
            Self::Unavailable(_) => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
            Self::Passed(status, code, _, _) => (*status, code),
            Self::Disabled(code, _) => (StatusCode::SERVICE_UNAVAILABLE, code),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = self.parts();
        if let Self::Internal(error) = &self {
            tracing::error!(error = ?error, "request failed");
        }
        let mut body = json!({ "error": { "code": code, "message": self.to_string() } });
        if let Self::Passed(_, _, _, Some(notice)) = &self {
            body["error"]["notice"] = notice.clone();
        }
        let mut response = (status, Json(body)).into_response();
        if matches!(self, Self::RateLimited) {
            response
                .headers_mut()
                .insert("retry-after", axum::http::HeaderValue::from_static("30"));
        }
        response
    }
}

/// `true` when a database error is a unique-constraint violation on `constraint`.
pub fn is_unique(entry: &sqlx::Error, constraint: &str) -> bool {
    matches!(entry, sqlx::Error::Database(d) if d.is_unique_violation() && d.constraint() == Some(constraint))
}
