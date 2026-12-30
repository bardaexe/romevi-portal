// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The address a request came from: the socket's peer, or the reverse proxy's header when one is
//! configured (the API must then be reachable only through that proxy), or the website's proxy's
//! word when the request proves it came through it.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use axum::extract::{ConnectInfo, FromRequestParts, Request};
use axum::http::HeaderMap;
use axum::http::request::Parts;

use crate::platform::config::Config;
use crate::platform::error::ApiError;

/// The client's address, put on the request by the client-address middleware.
#[derive(Clone, Copy, Debug)]
pub struct ClientIp(pub IpAddr);

impl<S: Send + Sync> FromRequestParts<S> for ClientIp {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        parts
            .extensions
            .get::<ClientIp>()
            .copied()
            .ok_or_else(|| ApiError::Internal(anyhow::anyhow!("client address middleware missing")))
    }
}

/// Where the website says the visitor's address is: its proxy Function sets the first; the second is
/// Vercel's own, on the requests vercel.json hands to the API without the Function (it takes the
/// first off those, so a visitor cannot name another address).
const VISITOR_HEADERS: [&str; 2] = ["x-romevi-client-ip", "x-vercel-forwarded-for"];

/// The visitor's address as the website reports it, when the request proves it came through the
/// website (`Config::proxy_secret`).
fn proxied(config: &Config, headers: &HeaderMap) -> Option<IpAddr> {
    use subtle::ConstantTimeEq;
    let secret = config.proxy_secret.as_ref()?;
    let given = headers.get("x-romevi-proxy")?.as_bytes();
    if !bool::from(given.ct_eq(secret.as_bytes())) {
        return None;
    }
    VISITOR_HEADERS
        .iter()
        .find_map(|name| headers.get(*name))?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// The first address in the configured proxy header.
fn forwarded(config: &Config, headers: &HeaderMap) -> Option<IpAddr> {
    let name = config.client_ip_header.as_ref()?;
    headers
        .get(name)?
        .to_str()
        .ok()?
        .split(',')
        .next()?
        .trim()
        .parse()
        .ok()
}

/// Where `request` came from.
pub fn resolve(config: &Config, request: &Request) -> IpAddr {
    proxied(config, request.headers())
        .or_else(|| forwarded(config, request.headers()))
        .or_else(|| {
            request
                .extensions()
                .get::<ConnectInfo<SocketAddr>>()
                .map(|connect_info| connect_info.0.ip())
        })
        .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_website_is_believed_only_with_the_secret() {
        let config = Config::for_tests(String::new());
        let secret = config.proxy_secret.as_ref().unwrap().as_str();
        // (secret, the Function's header, Vercel's header, believed)
        for (given, function, vercel, believed) in [
            (secret, Some("192.0.2.1"), None, Some("192.0.2.1")),
            (secret, None, Some("192.0.2.2"), Some("192.0.2.2")),
            (
                secret,
                Some("192.0.2.1"),
                Some("192.0.2.2"),
                Some("192.0.2.1"),
            ),
            (secret, None, None, None),
            ("another", None, Some("192.0.2.2"), None),
        ] {
            let mut headers = HeaderMap::new();
            headers.insert("x-romevi-proxy", given.parse().unwrap());
            for (name, address) in VISITOR_HEADERS.into_iter().zip([function, vercel]) {
                if let Some(address) = address {
                    headers.insert(name, address.parse().unwrap());
                }
            }
            let expected = believed.map(|address| address.parse().unwrap());
            assert_eq!(proxied(&config, &headers), expected);
        }
    }
}
