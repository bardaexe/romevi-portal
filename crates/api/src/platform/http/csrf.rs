// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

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
    if headers
        .get("x-romevi-csrf")
        .and_then(|header| header.to_str().ok())
        != Some("1")
    {
        return Err(forbidden);
    }
    if let Some(given) = headers.get(header::ORIGIN)
        && given.to_str().ok() != Some(origin)
    {
        return Err(forbidden);
    }
    if let Some(site) = headers
        .get("sec-fetch-site")
        .and_then(|header| header.to_str().ok())
        && site != "same-origin"
        && site != "none"
    {
        return Err(forbidden);
    }
    Ok(())
}

/// A path whose callers carry their own credential (a header, not a cookie), so that a page on
/// another site cannot forge their requests. Each feature declares its own (`CSRF_EXEMPT`); the
/// middleware collects them.
#[derive(Clone, Copy, Debug)]
pub enum Exempt {
    /// Every path that starts with this.
    Prefix(&'static str),
    /// This path only.
    Path(&'static str),
    /// Every path that starts with this, when the request carries a launcher token.
    Launcher(&'static str),
}

impl Exempt {
    /// Whether a request to `path` (with a launcher token when `launcher`) needs no check.
    pub fn covers(self, path: &str, launcher: bool) -> bool {
        match self {
            Exempt::Prefix(prefix) => path.starts_with(prefix),
            Exempt::Path(exempt_path) => path == exempt_path,
            Exempt::Launcher(prefix) => launcher && path.starts_with(prefix),
        }
    }
}
