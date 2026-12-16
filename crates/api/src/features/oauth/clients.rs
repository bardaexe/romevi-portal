// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The registered clients, and the checks on what a client sends.

use crate::identity::launcher_token::SCOPE_LAUNCHER;

/// A registered client. All are public clients (RFC 6749 §2.1): programs on people's computers
/// cannot keep a secret, so PKCE is what binds a code to the program that asked for it.
pub struct Client {
    pub id: &'static str,
    /// Shown on the approval page.
    pub name: &'static str,
    pub scopes: &'static [&'static str],
}

pub const CLIENTS: &[Client] = &[Client {
    id: "romevi-launcher",
    name: "ROME VI launcher",
    scopes: &[SCOPE_LAUNCHER],
}];

pub fn client(id: &str) -> Option<&'static Client> {
    CLIENTS.iter().find(|c| c.id == id)
}

/// The loopback address a code may be sent to (RFC 8252 §7.3): `http://127.0.0.1:<port>/callback`
/// or the IPv6 form, on a port a program may open without privileges. Not `localhost`, which a
/// hosts file can point elsewhere.
pub fn loopback(redirect: &str) -> bool {
    let Ok(url) = url::Url::parse(redirect) else {
        return false;
    };
    let host_ok = matches!(url.host_str(), Some("127.0.0.1") | Some("[::1]"));
    redirect.len() <= 255
        && url.scheme() == "http"
        && host_ok
        && url.port().is_some_and(|p| p >= 1024)
        && url.path() == "/callback"
        && url.query().is_none()
        && url.fragment().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// `min` to `max` characters of base64url, plus `extra`.
pub fn url_safe(text: &str, min: usize, max: usize, extra: &[u8]) -> bool {
    (min..=max).contains(&text.len())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || extra.contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_loopback_callbacks_are_taken() {
        assert!(loopback("http://127.0.0.1:53682/callback"));
        assert!(loopback("http://[::1]:53682/callback"));
        for bad in [
            "https://127.0.0.1:53682/callback",
            "http://localhost:53682/callback",
            "http://127.0.0.1/callback",
            "http://127.0.0.1:80/callback",
            "http://127.0.0.1:53682/other",
            "http://127.0.0.1:53682/callback?x=1",
            "http://evil.example:53682/callback",
            "http://user@127.0.0.1:53682/callback",
        ] {
            assert!(!loopback(bad), "{bad}");
        }
    }

    #[test]
    fn every_client_has_a_known_scope() {
        for c in CLIENTS {
            assert!(
                !c.scopes.is_empty() && c.scopes.iter().all(|s| *s == SCOPE_LAUNCHER),
                "{}",
                c.id
            );
        }
    }
}
