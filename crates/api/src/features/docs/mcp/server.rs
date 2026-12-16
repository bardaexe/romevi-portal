// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The server: who it is, what it can do, and its HTTP service.

use std::sync::Arc;

use rmcp::handler::server::router::prompt::PromptRouter;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::model::{
    Implementation, ListResourcesResult, PaginatedRequestParams, ReadResourceRequestParams,
    ReadResourceResponse, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler, prompt_handler, tool_handler};

use super::resources;
use crate::features::docs::Library;

/// The most a request body may be: tool calls are small.
const BODY_LIMIT: usize = 64 * 1024;

pub const INSTRUCTIONS: &str = "ROME VI is a multiplayer platform for GTA VI. A resource is a folder with a \
manifest.lua (`scripts { 'server.lua' }` lists its Lua scripts) whose scripts run on the server. The scripting API \
is classes and groups: a dot on a class or a group (Player.Get(3), Http.Get(url)), a colon on an object \
(player:SetHealth(200)), properties read without a call (player.Name), and hooks that take a handler \
(Player.OnDied(function(player, death) ... end)). Every handler runs as its own thread, so Thread.Wait and \
promise:Await() work in it. Code that must run in a player's game every frame is an InGameFunction. Natives are \
called by the game's own names under their domain: Native.<Domain>.<NAME>(...) inside an in-game function, \
player.Native.<Domain>.<NAME>(...) from the server (sent, returns nothing) and \
player.Native.Await.<Domain>.<NAME>(...) from the server in a thread (waits for the result). Where a class has a \
method for something, use it rather than a native.\n\n\
This server answers from ROME VI's documentation: guides for server owners, script developers and players; the \
reference (classes and groups with their functions, methods, properties and hooks; shapes; events; commands; \
settings; manifest keys; ACEs); GTA VI's natives; and the game catalog. Search with search_docs, then read with \
get_page, get_reference or get_native. Reference ids look like ref:class/Player, ref:function/Player.Get, \
ref:method/Player:SetHealth, ref:property/Player.Name, ref:hook/Player.OnDied and ref:native/GET_ENTITY_HEALTH; \
guides cite them as Markdown links. get_reference of a class gives every member with its example. A name that is \
not in the reference does not exist: look it up instead of guessing. GTA VI's natives differ from GTA V's: always \
look a native up (its domain, its arguments) instead of assuming them.";

#[derive(Clone)]
pub struct DocsServer {
    pub(super) docs: Library,
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

impl DocsServer {
    pub fn new(docs: Library) -> Self {
        Self {
            docs,
            tool_router: Self::tool_router(),
            prompt_router: Self::prompt_router(),
        }
    }
}

#[tool_handler(router = self.tool_router)]
#[prompt_handler(router = self.prompt_router)]
impl ServerHandler for DocsServer {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_prompts()
                .enable_resources()
                .build(),
        )
        .with_instructions(INSTRUCTIONS);
        info.server_info = Implementation::new("romevi-docs", env!("CARGO_PKG_VERSION"))
            .with_title("ROME VI documentation");
        info
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(resources::list(&self.docs.current()))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        resources::read(&self.docs.current(), &request.uri)
    }
}

/// The HTTP service for `/mcp`. Any Host and Origin are accepted: the data is public, nothing
/// is signed in, and nothing changes, so there is nothing for DNS rebinding or a cross-site page
/// to reach that the open internet cannot.
pub fn service(docs: Library) -> StreamableHttpService<DocsServer, NeverSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_max_request_body_bytes(BODY_LIMIT)
        .disable_allowed_hosts()
        .disable_allowed_origins();
    StreamableHttpService::new(
        move || Ok(DocsServer::new(docs.clone())),
        Arc::new(NeverSessionManager::default()),
        config,
    )
}
