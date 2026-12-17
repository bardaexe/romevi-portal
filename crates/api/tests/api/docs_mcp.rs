// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

use crate::support::*;

/// The docs' MCP server: no sign-in, no CSRF header, from any site, and limited by address.
pub async fn docs_mcp_is_public(env: &Env) {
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
