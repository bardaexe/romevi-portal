// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The docs' MCP server over real HTTP, as a client sees it: initialize, list the tools, call
//! some, list and read a resource, get a prompt. (Through the whole router, with its CSRF
//! exemption and rate limit, in `api.rs`.)

#![allow(clippy::unwrap_used)]

use axum::Router;
use serde_json::{Value, json};

/// Serves the MCP server with the docs of the romevi-docs checkout: `PORTAL_DOCS_DIR`, else
/// the one beside romevi-portal.
async fn serve() -> String {
    let directory = std::env::var_os("PORTAL_DOCS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../../romevi-docs").into());
    let docs = romevi_portal_api::features::docs::Library::default();
    let loading = docs.clone();
    tokio::task::spawn_blocking(move || loading.load_dir(&directory))
        .await
        .unwrap()
        .expect("romevi-docs checked out beside romevi-portal, or PORTAL_DOCS_DIR");
    let app =
        Router::new().route_service("/mcp", romevi_portal_api::features::docs::mcp_service(docs));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}/mcp")
}

struct Client {
    url: String,
    http: reqwest::Client,
    version: Option<String>,
    next: u64,
}

impl Client {
    async fn rpc(&mut self, method: &str, params: Value) -> Value {
        self.next += 1;
        let mut request = self
            .http
            .post(&self.url)
            .header("accept", "application/json, text/event-stream")
            .json(
                &json!({ "jsonrpc": "2.0", "id": self.next, "method": method, "params": params }),
            );
        if let Some(version) = &self.version {
            request = request.header("mcp-protocol-version", version);
        }
        let response = request.send().await.unwrap();
        let status = response.status();
        let text = response.text().await.unwrap();
        assert!(status.is_success(), "{method}: {status} {text}");
        let body: Value =
            serde_json::from_str(&text).unwrap_or_else(|_| panic!("{method}: not JSON: {text}"));
        assert!(body.get("error").is_none(), "{method}: {body}");
        assert_eq!(body["id"], self.next);
        body["result"].clone()
    }

    async fn tool(&mut self, name: &str, arguments: Value) -> (String, bool) {
        let result = self
            .rpc(
                "tools/call",
                json!({ "name": name, "arguments": arguments }),
            )
            .await;
        let text = result["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        (text, result["isError"] == true)
    }
}

#[tokio::test]
async fn mcp_over_http() {
    let url = serve().await;
    let mut client = Client {
        url,
        http: reqwest::Client::new(),
        version: None,
        next: 0,
    };

    let init = client
        .rpc(
            "initialize",
            json!({
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" }
            }),
        )
        .await;
    assert_eq!(init["serverInfo"]["name"], "romevi-docs");
    assert!(init["capabilities"]["tools"].is_object());
    assert!(init["capabilities"]["resources"].is_object());
    assert!(init["capabilities"]["prompts"].is_object());
    assert!(init["instructions"].as_str().unwrap().contains("ROME VI"));
    client.version = init["protocolVersion"].as_str().map(str::to_owned);

    let tools = client.rpc("tools/list", json!({})).await;
    let mut names: Vec<&str> = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(
        names,
        [
            "get_catalog",
            "get_native",
            "get_page",
            "get_reference",
            "list_namespaces",
            "list_reference",
            "search_docs",
            "search_natives"
        ]
    );
    let search = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "search_docs")
        .unwrap();
    assert_eq!(search["inputSchema"]["required"], json!(["query"]));
    assert_eq!(search["annotations"]["readOnlyHint"], true);
    let catalog_tool = tools["tools"]
        .as_array()
        .unwrap()
        .iter()
        .find(|tool| tool["name"] == "get_catalog")
        .unwrap();
    assert!(
        catalog_tool["description"]
            .as_str()
            .unwrap()
            .contains("styles")
    );

    let (text, error) = client
        .tool("search_docs", json!({ "query": "Player.Get" }))
        .await;
    assert!(!error, "{text}");
    let hits: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(hits["results"][0]["id"], "ref:function/Player.Get");

    let (text, error) = client
        .tool("get_reference", json!({ "id": "ref:class/Player" }))
        .await;
    assert!(!error, "{text}");
    assert!(text.starts_with("# Player (class)"), "{text}");
    assert!(text.contains("`ref:method/Player:SetHealth`"), "{text}");

    let (text, error) = client
        .tool("list_reference", json!({ "kind": "hook" }))
        .await;
    assert!(!error, "{text}");
    assert!(text.contains("ref:hook/Player.OnDied"), "{text}");

    let (text, error) = client
        .tool("get_native", json!({ "name_or_hash": "SET_ENTITY_HEALTH" }))
        .await;
    assert!(!error, "{text}");
    assert!(text.starts_with("# SET_ENTITY_HEALTH"), "{text}");
    assert!(
        text.contains("player.Native.Await.Entity.SET_ENTITY_HEALTH("),
        "{text}"
    );

    let (text, error) = client
        .tool(
            "search_natives",
            json!({ "query": "SET_ENTITY_HEALTH", "limit": 1 }),
        )
        .await;
    assert!(!error, "{text}");
    let found: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(found["results"][0]["domain"], "Entity");
    assert!(
        found["results"][0]["calls"]["server"]
            .as_str()
            .unwrap()
            .starts_with("player.Native.Entity.SET_ENTITY_HEALTH(")
    );

    let (text, error) = client
        .tool("get_reference", json!({ "id": "ref:function/NotAThing" }))
        .await;
    assert!(error, "a missing entry is a tool error: {text}");

    let resources = client.rpc("resources/list", json!({})).await;
    let uri = resources["resources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|resource| resource["uri"].as_str().unwrap())
        .find(|uri| *uri == "romevi://docs/owners/install")
        .expect("the install guide as a resource")
        .to_owned();
    let read = client.rpc("resources/read", json!({ "uri": uri })).await;
    assert_eq!(read["contents"][0]["mimeType"], "text/markdown");
    assert!(read["contents"][0]["text"].as_str().unwrap().len() > 200);

    let prompts = client.rpc("prompts/list", json!({})).await;
    let mut names: Vec<&str> = prompts["prompts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|prompt| prompt["name"].as_str().unwrap())
        .collect();
    names.sort_unstable();
    assert_eq!(names, ["port_resource", "write_resource"]);
    let prompt = client
        .rpc(
            "prompts/get",
            json!({ "name": "port_resource", "arguments": { "resource": "fx_version 'cerulean'" } }),
        )
        .await;
    let text = prompt["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(text.contains("fx_version 'cerulean'"));
    assert!(text.contains("player.Native.<Domain>.<NAME>"), "{text}");
    // The prompt's own words name no other platform; the porting guide it quotes may.
    let own = text.split("The porting guide (").next().unwrap();
    assert!(!own.contains("FiveM"), "{own}");
    // The first name still answers, unlisted.
    let old = client
        .rpc(
            "prompts/get",
            json!({ "name": "port_fivem_resource", "arguments": { "resource": "fx_version 'cerulean'" } }),
        )
        .await;
    assert_eq!(old["messages"], prompt["messages"]);
    let prompt = client
        .rpc(
            "prompts/get",
            json!({ "name": "write_resource", "arguments": { "idea": "heal on a key" } }),
        )
        .await;
    let text = prompt["messages"][0]["content"]["text"].as_str().unwrap();
    assert!(
        text.contains("heal on a key") && text.contains("scripts {"),
        "{text}"
    );
    assert!(!text.contains("FiveM"), "{text}");

    // Stateless: a call needs no initialize first (what a bare `curl` does).
    let mut bare = Client {
        url: client.url.clone(),
        http: reqwest::Client::new(),
        version: None,
        next: 0,
    };
    let (text, error) = bare.tool("list_namespaces", json!({})).await;
    assert!(!error && text.contains("ENTITY"), "{text}");
}
