// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Cross-site request forgery protection for the browser API.
//!
//! A state-changing request must carry `X-ROMEVI-CSRF: 1`. A page on another site cannot add a
//! custom header to a cross-origin request without a CORS preflight, which this API never
//! grants. When the browser says where the request came from (`Origin`, `Sec-Fetch-Site`),
//! that must be the portal too. Session cookies are `SameSite=Lax` on top of this.
//!
//! Which requests are exempt (they carry their own credential, not a cookie) is decided by the
//! middleware that calls [`check`].

use axum::http::Method;
use axum::http::header::{self, HeaderMap};

use crate::platform::error::{ApiError, ApiResult};

/// A request that changes nothing needs no check.
pub fn safe(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::OPTIONS)
}

/// Refuses a request that did not come from the portal at `origin`.
pub fn check(origin: &str, headers: &HeaderMap) -> ApiResult<()> {
    let forbidden =
        ApiError::Forbidden("this request was refused: it did not come from the portal");
    if headers.get("x-romevi-csrf").and_then(|v| v.to_str().ok()) != Some("1") {
        return Err(forbidden);
    }
    if let Some(given) = headers.get(header::ORIGIN)
        && given.to_str().ok() != Some(origin)
    {
        return Err(forbidden);
    }
    if let Some(site) = headers.get("sec-fetch-site").and_then(|v| v.to_str().ok())
        && site != "same-origin"
        && site != "none"
    {
        return Err(forbidden);
    }
    Ok(())
}
