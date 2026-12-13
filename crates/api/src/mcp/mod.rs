//! The documentation's MCP server at `/mcp`: read-only, no sign-in, Streamable HTTP
//! (`rmcp`, the official SDK), stateless so any instance answers any request. Tools search and
//! read the guides, the reference, the natives and the game catalog; the guides are resources
//! too; two prompts start common jobs. Everything comes from the data embedded at build time
//! (`docs.rs`). The caller rate-limits it (`limits.mcp`).

pub mod docs;

use std::sync::Arc;

use rmcp::handler::server::router::prompt::PromptRouter;
use rmcp::handler::server::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{
    Implementation, ListResourcesResult, PaginatedRequestParams, PromptMessage,
    ReadResourceRequestParams, ReadResourceResponse, ReadResourceResult, Resource,
    ResourceContents, Role, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{
    ErrorData, RoleServer, ServerHandler, prompt, prompt_handler, prompt_router, schemars, tool,
    tool_handler, tool_router,
};
use serde::Deserialize;
use serde_json::{Value, json};

use self::docs::{DOCS, SITE, entry_summary, native_summary, signature};

/// The most a request body may be: tool calls are small.
const BODY_LIMIT: usize = 64 * 1024;

const INSTRUCTIONS: &str = "ROME VI is a multiplayer platform for GTA VI. Resources are Lua and run on the server only; \
the server runs game natives in a player's game with InvokeNative/AwaitNative. This server answers from ROME VI's \
documentation: guides for server owners, script developers and players; the reference (functions, events, commands, \
settings, manifest keys, classes, ACEs); GTA VI's natives; and the game catalog. Search with search_docs, then read with \
get_page, get_reference or get_native. Reference ids look like ref:function/SpawnPlayer; guides cite them as Markdown \
links. GTA VI's natives differ from GTA V's: always look a native up instead of assuming its arguments.";

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchDocsArgs {
    /// Words, a name (SpawnPlayer, sv_maxclients, GET_ENTITY_COORDS) or a native's hash (0x…).
    pub query: String,
    /// Only guides for: owners, developers or players.
    pub audience: Option<String>,
    /// Only one kind: guide, function, event, command, setting, manifest, class, convar, ace, principal, ingame, legacy or native.
    pub kind: Option<String>,
    /// How many results, at most 50 (default 15).
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetPageArgs {
    /// The guide's path, as search_docs gives it: owners/install, developers/natives; index for the home page.
    pub path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetReferenceArgs {
    /// A reference id: ref:function/SpawnPlayer, ref:event/playerJoining, ref:command/ensure, ref:native/GET_ENTITY_COORDS. A bare name works when only one entry has it.
    pub id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListReferenceArgs {
    /// function, ingame, legacy, class, event, command, setting, convar, manifest, ace or principal. For natives use list_namespaces and search_natives.
    pub kind: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchNativesArgs {
    /// A name (GET_ENTITY_COORDS), FiveM's spelling (GetEntityCoords), words (entity coords) or a hash (0x…). Empty with a namespace lists the namespace.
    pub query: String,
    /// Only this namespace: ENTITY, PED, VEHICLE… (see list_namespaces).
    pub namespace: Option<String>,
    /// Only natives whose name is confirmed and whose parameters all have real names and types.
    pub documented_only: Option<bool>,
    /// How many results, at most 100 (default 20).
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetNativeArgs {
    /// The native's name (SET_ENTITY_HEALTH), FiveM's spelling (SetEntityHealth) or its hash (0x6B76DC1F3AE6E6A3).
    pub name_or_hash: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCatalogArgs {
    /// vehicles, weapons, weapon_specs, peds or objects.
    pub kind: String,
    /// A name, display name, class or hash. Objects: part of a name, or a key (0x…).
    pub query: Option<String>,
    /// How many results, at most 100 (default 20).
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PortArgs {
    /// The FiveM resource: its fxmanifest.lua and scripts pasted in, or what it does.
    pub resource: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WriteArgs {
    /// What the resource should do.
    pub idea: String,
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn limit(given: Option<u32>, default: usize, most: usize) -> usize {
    given.map_or(default, |l| (l as usize).clamp(1, most))
}

#[derive(Clone)]
pub struct DocsServer {
    tool_router: ToolRouter<Self>,
    prompt_router: PromptRouter<Self>,
}

impl Default for DocsServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router]
impl DocsServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
            prompt_router: Self::prompt_router(),
        }
    }

    #[tool(
        description = "Search ROME VI's documentation: guides (by part), reference entries and natives. Returns ranked results with an id (page:<path> for a guide, ref:<kind>/<name> for the reference), a title, the page's address and a snippet.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn search_docs(
        &self,
        Parameters(args): Parameters<SearchDocsArgs>,
    ) -> Result<String, String> {
        let audience = args.audience.as_deref().filter(|a| !a.is_empty());
        if let Some(a) = audience
            && !["owners", "developers", "players"].contains(&a)
        {
            return Err(format!(
                "audience is owners, developers or players, not {a}"
            ));
        }
        let kind = args.kind.as_deref().filter(|k| !k.is_empty());
        let hits = DOCS.search(&args.query, audience, kind, limit(args.limit, 15, 50));
        if hits.is_empty() {
            return Ok(format!(
                "Nothing matches \"{}\". Try other words, or a name.",
                args.query
            ));
        }
        Ok(pretty(&json!({ "results": hits })))
    }

    #[tool(
        description = "Read a guide's Markdown by its path (owners/install, developers/natives, players/joining; index for the home page). Links of the form ref:<kind>/<name> are reference ids for get_reference.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_page(&self, Parameters(args): Parameters<GetPageArgs>) -> Result<String, String> {
        let Some(guide) = DOCS.guide(&args.path) else {
            let paths: Vec<&str> = DOCS
                .guides
                .iter()
                .map(|g| {
                    if g.path.is_empty() {
                        "index"
                    } else {
                        g.path.as_str()
                    }
                })
                .collect();
            return Err(format!(
                "No guide at {}. The guides: {}",
                args.path,
                paths.join(", ")
            ));
        };
        Ok(format!(
            "---\ntitle: {}\ndescription: {}\naudience: {}\nsection: {}\nurl: {}\n---\n\n{}",
            guide.title,
            guide.description,
            guide.audience,
            guide.section,
            guide.url(),
            guide.body.trim_start()
        ))
    }

    #[tool(
        description = "Get one reference entry by its id (ref:function/SpawnPlayer, ref:event/playerDropped, ref:command/ensure, ref:setting/sv_maxclients, ref:manifest/ui_page, ref:native/GET_ENTITY_COORDS…): a readable summary, then the entry as JSON.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_reference(
        &self,
        Parameters(args): Parameters<GetReferenceArgs>,
    ) -> Result<String, String> {
        let raw = args.id.trim();
        let id = if raw.starts_with("ref:") {
            raw.to_owned()
        } else {
            format!("ref:{raw}")
        };
        if let Some(native) = id.strip_prefix("ref:native/") {
            return self.native_text(native);
        }
        if let Some(entry) = DOCS.entry(&id) {
            return Ok(format!(
                "{}\n```json\n{}\n```",
                entry_summary(entry),
                pretty(&entry.value)
            ));
        }
        // A bare name: the one entry that has it, or the native.
        let named: Vec<_> = DOCS
            .entries
            .iter()
            .filter(|e| e.name.eq_ignore_ascii_case(raw))
            .collect();
        match named.as_slice() {
            [one] => Ok(format!(
                "{}\n```json\n{}\n```",
                entry_summary(one),
                pretty(&one.value)
            )),
            [] if DOCS.native(raw).is_some() => self.native_text(raw),
            [] => Err(format!(
                "No reference entry {raw}. Search for it with search_docs."
            )),
            many => Err(format!(
                "{raw} names several entries: {}. Ask for one by its id.",
                many.iter()
                    .map(|e| e.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }

    #[tool(
        description = "List every reference entry of a kind (function, ingame, legacy, class, event, command, setting, convar, manifest, ace, principal) with its id, summary and status.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn list_reference(
        &self,
        Parameters(args): Parameters<ListReferenceArgs>,
    ) -> Result<String, String> {
        let kind = args.kind.trim().to_lowercase();
        let kind = match kind.as_str() {
            "functions" => "function",
            "classes" => "class",
            "events" => "event",
            "commands" => "command",
            "settings" => "setting",
            "convars" => "convar",
            "aces" => "ace",
            "principals" => "principal",
            "manifest keys" | "manifest_keys" => "manifest",
            k => k,
        };
        if kind == "native" || kind == "natives" {
            return Err("There are thousands of natives: use list_namespaces, then search_natives with a namespace.".to_owned());
        }
        let list: Vec<Value> = DOCS
            .entries
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| {
                let mut v = json!({ "id": e.id, "summary": e.summary });
                if let Some(status) = &e.status {
                    v["status"] = Value::String(status.clone());
                }
                v
            })
            .collect();
        if list.is_empty() {
            return Err(format!(
                "No reference kind {kind}. The kinds: function, ingame, legacy, class, event, command, setting, convar, manifest, ace, principal."
            ));
        }
        Ok(pretty(
            &json!({ "kind": kind, "count": list.len(), "entries": list }),
        ))
    }

    #[tool(
        description = "Search GTA VI's natives by name, FiveM spelling, words or hash, optionally in one namespace or only fully documented ones. Returns name, hash, namespace, how sure the name is, and the signature.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn search_natives(
        &self,
        Parameters(args): Parameters<SearchNativesArgs>,
    ) -> Result<String, String> {
        if args.query.trim().is_empty() && args.namespace.is_none() {
            return Err("Give a query, a namespace, or both.".to_owned());
        }
        let found = DOCS.search_natives(
            &args.query,
            args.namespace.as_deref(),
            args.documented_only.unwrap_or(false),
            limit(args.limit, 20, 100),
        );
        if found.is_empty() {
            return Ok(format!("No native matches \"{}\".", args.query));
        }
        let results: Vec<Value> = found
            .iter()
            .map(|&(i, _)| {
                let n = &DOCS.natives[i];
                json!({
                    "name": n.name,
                    "hash": n.hash,
                    "namespace": n.namespace,
                    "confidence": n.confidence,
                    "documented": n.documented,
                    "refused": n.refused,
                    "signature": signature(n),
                })
            })
            .collect();
        Ok(pretty(&json!({ "results": results })))
    }

    #[tool(
        description = "Get one native by name, FiveM spelling or hash: its signature, how a server script calls it, its parameters, result, hash, how sure its name is, and examples, then the entry as JSON.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_native(
        &self,
        Parameters(args): Parameters<GetNativeArgs>,
    ) -> Result<String, String> {
        self.native_text(&args.name_or_hash)
    }

    #[tool(
        description = "List the natives' namespaces, with how many natives each has and how many are fully documented.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn list_namespaces(&self) -> String {
        let list: Vec<Value> = DOCS
            .namespaces()
            .into_iter()
            .map(|(name, count, documented)| json!({ "namespace": name, "natives": count, "documented": documented }))
            .collect();
        pretty(&json!({ "game_build": DOCS.game_build, "namespaces": list }))
    }

    #[tool(
        description = "Look up the game catalog: vehicles, weapons, weapon_specs, peds or objects, by name, display name, class or hash. Models (vehicles, peds, objects): `hash` is the 64-bit model key model natives take (pass the name, or GetModelKey(name)); `joaat` is the 32-bit name hash GetHashKey gives, which model natives don't take. Weapons: `hash` is the 32-bit key weapon natives take.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_catalog(
        &self,
        Parameters(args): Parameters<GetCatalogArgs>,
    ) -> Result<String, String> {
        let Some(catalog) = DOCS.catalog.as_ref() else {
            return Err("The game catalog is not published yet.".to_owned());
        };
        let kind = args.kind.trim().to_lowercase();
        let query = args.query.unwrap_or_default();
        let Some(results) = DOCS.catalog_search(&kind, &query, limit(args.limit, 20, 100)) else {
            let mut kinds: Vec<&str> = catalog.kinds.iter().map(|(k, _)| k.as_str()).collect();
            if !catalog.objects.is_empty() {
                kinds.push("objects");
            }
            return Err(format!(
                "No catalog kind {kind}. The kinds: {}.",
                kinds.join(", ")
            ));
        };
        Ok(pretty(&json!({
            "kind": kind,
            "game_build": catalog.game_build,
            "results": results,
            "page": format!("{SITE}/docs/catalog/{kind}"),
        })))
    }
}

impl DocsServer {
    fn native_text(&self, query: &str) -> Result<String, String> {
        match DOCS.native(query) {
            Some(n) => Ok(format!(
                "{}\n```json\n{}\n```",
                native_summary(n),
                pretty(&n.value)
            )),
            None => Err(format!(
                "No native {query}. Search for it with search_natives."
            )),
        }
    }

    fn guide_body(path: &str) -> String {
        DOCS.guide(path)
            .map(|g| g.body.trim_start().to_owned())
            .unwrap_or_default()
    }
}

#[prompt_router]
impl DocsServer {
    #[prompt(
        name = "port_fivem_resource",
        description = "Port a FiveM resource to ROME VI: what each part becomes, with the porting guide at hand."
    )]
    pub async fn port_fivem_resource(
        &self,
        Parameters(args): Parameters<PortArgs>,
    ) -> Vec<PromptMessage> {
        let text = format!(
            "Port this FiveM resource to ROME VI.\n\nOn ROME VI every script runs on the server: there are no client scripts. \
Move client logic to the server, and run what must happen in a player's game with natives (InvokeNative, AwaitNative) or in-game \
functions. GTA VI's natives are not GTA V's: look each one up with get_native before using it. Check every function, event and \
manifest key with get_reference, and cite reference ids. Give the new manifest.lua and scripts in full, then a list of what \
changed and anything that cannot be ported.\n\nThe porting guide ({SITE}/docs/developers/porting):\n\n{}\n\nThe resource:\n\n{}",
            Self::guide_body("developers/porting"),
            args.resource
        );
        vec![PromptMessage::new_text(Role::User, text)]
    }

    #[prompt(
        name = "write_resource",
        description = "Write a new ROME VI resource from an idea, checked against the reference."
    )]
    pub async fn write_resource(
        &self,
        Parameters(args): Parameters<WriteArgs>,
    ) -> Vec<PromptMessage> {
        let text = format!(
            "Write a ROME VI resource that does this: {}\n\nResources are Lua and run on the server only. Look up every function, \
event and native you use (search_docs, get_reference, get_native) instead of assuming FiveM's or GTA V's; cite reference ids. \
Give manifest.lua and the scripts in full, and how to install it (server.cfg).\n\nYour first resource ({SITE}/docs/developers/first-resource):\n\n{}",
            args.idea,
            Self::guide_body("developers/first-resource")
        );
        vec![PromptMessage::new_text(Role::User, text)]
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
        Ok(ListResourcesResult::with_all_items(
            DOCS.guides
                .iter()
                .map(|g| {
                    Resource::new(
                        g.uri(),
                        if g.path.is_empty() {
                            "index".to_owned()
                        } else {
                            g.path.clone()
                        },
                    )
                    .with_title(g.title.clone())
                    .with_description(g.description.clone())
                    .with_mime_type("text/markdown")
                    .with_size(g.body.len() as u64)
                })
                .collect(),
        ))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let guide = request
            .uri
            .strip_prefix("romevi://docs/")
            .and_then(|path| DOCS.guide(path))
            .ok_or_else(|| {
                ErrorData::resource_not_found(format!("no guide at {}", request.uri), None)
            })?;
        Ok(
            ReadResourceResult::new(vec![ResourceContents::TextResourceContents {
                uri: request.uri.clone(),
                mime_type: Some("text/markdown".to_owned()),
                text: guide.body.trim_start().to_owned(),
                meta: None,
            }])
            .into(),
        )
    }
}

/// The HTTP service for `/mcp`. Any Host and Origin are accepted: the data is public, nothing
/// is signed in, and nothing changes, so there is nothing for DNS rebinding or a cross-site page
/// to reach that the open internet cannot.
pub fn service() -> StreamableHttpService<DocsServer, NeverSessionManager> {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_max_request_body_bytes(BODY_LIMIT)
        .disable_allowed_hosts()
        .disable_allowed_origins();
    StreamableHttpService::new(
        || Ok(DocsServer::new()),
        Arc::new(NeverSessionManager::default()),
        config,
    )
}

/// Parses the embedded documentation now rather than on the first request.
pub fn warm() {
    let docs = &*DOCS;
    tracing::debug!(
        guides = docs.guides.len(),
        entries = docs.entries.len(),
        natives = docs.natives.len(),
        "docs loaded"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> DocsServer {
        DocsServer::new()
    }

    #[test]
    fn the_embedded_docs_load() {
        assert!(DOCS.guides.len() > 30, "guides: {}", DOCS.guides.len());
        assert!(DOCS.guides.iter().any(|g| g.path.is_empty()), "a home page");
        assert!(DOCS.entries.len() > 300, "entries: {}", DOCS.entries.len());
        assert!(DOCS.natives.len() > 5000, "natives: {}", DOCS.natives.len());
        assert!(DOCS.namespaces().len() > 40);
    }

    #[test]
    fn search_finds_guides_reference_and_natives() {
        let hits = DOCS.search("SpawnPlayer", None, None, 10);
        assert_eq!(hits[0].id, "ref:function/SpawnPlayer");
        let hits = DOCS.search("install", Some("owners"), Some("guide"), 10);
        assert!(
            hits.iter().any(|h| h.id == "page:owners/install"),
            "{hits:?}"
        );
        let hits = DOCS.search("entity health", None, Some("native"), 10);
        assert!(
            hits.iter().any(|h| h.title == "GET_ENTITY_HEALTH"),
            "{hits:?}"
        );
        assert!(DOCS.search("", None, None, 10).is_empty());
    }

    #[test]
    fn tools_answer() {
        let s = server();
        let page = s
            .get_page(Parameters(GetPageArgs {
                path: "/docs/owners/install#anything".to_owned(),
            }))
            .expect("the install guide");
        assert!(page.starts_with("---\ntitle: "));
        assert!(
            s.get_page(Parameters(GetPageArgs {
                path: "index".to_owned()
            }))
            .is_ok()
        );
        assert!(
            s.get_page(Parameters(GetPageArgs {
                path: "nope".to_owned()
            }))
            .is_err()
        );

        let entry = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:function/SpawnPlayer".to_owned(),
            }))
            .expect("SpawnPlayer");
        assert!(entry.starts_with("# SpawnPlayer (function)"));
        assert!(entry.contains("```json"));
        // A bare name, and a native through get_reference.
        assert!(
            s.get_reference(Parameters(GetReferenceArgs {
                id: "SpawnPlayer".to_owned()
            }))
            .is_ok()
        );
        assert!(
            s.get_reference(Parameters(GetReferenceArgs {
                id: "ref:native/GET_ENTITY_HEALTH".to_owned()
            }))
            .is_ok()
        );

        let native = s
            .get_native(Parameters(GetNativeArgs {
                name_or_hash: "GetEntityHealth".to_owned(),
            }))
            .expect("by FiveM's spelling");
        assert!(native.starts_with("# GET_ENTITY_HEALTH"));
        let hash = DOCS
            .native("GET_ENTITY_HEALTH")
            .expect("native")
            .hash
            .clone();
        assert!(DOCS.native(&hash.to_lowercase()).is_some(), "by hash");
        assert!(
            s.get_native(Parameters(GetNativeArgs {
                name_or_hash: "NOT_A_NATIVE".to_owned()
            }))
            .is_err()
        );

        let listed = s
            .list_reference(Parameters(ListReferenceArgs {
                kind: "events".to_owned(),
            }))
            .expect("events");
        assert!(listed.contains("ref:event/"));
        assert!(
            s.list_reference(Parameters(ListReferenceArgs {
                kind: "native".to_owned()
            }))
            .is_err()
        );

        let found = s
            .search_natives(Parameters(SearchNativesArgs {
                query: String::new(),
                namespace: Some("ENTITY".to_owned()),
                documented_only: Some(true),
                limit: Some(5),
            }))
            .expect("a namespace");
        let found: Value = serde_json::from_str(&found).expect("json");
        let results = found["results"].as_array().expect("results");
        assert_eq!(results.len(), 5);
        assert!(
            results
                .iter()
                .all(|r| r["namespace"] == "ENTITY" && r["documented"] == true)
        );
        assert!(s.list_namespaces().contains("\"ENTITY\""));
    }

    #[test]
    fn the_catalog_answers_when_present() {
        let s = server();
        let Some(catalog) = DOCS.catalog.as_ref() else {
            return;
        };
        if catalog.kinds.iter().any(|(k, _)| k == "weapons") {
            let out = s
                .get_catalog(Parameters(GetCatalogArgs {
                    kind: "weapons".to_owned(),
                    query: Some("pistol".to_owned()),
                    limit: Some(3),
                }))
                .expect("weapons");
            assert!(out.contains("\"results\""));
        }
        if let Some(name) = catalog.objects.first() {
            let key = format!("0x{:016X}", docs::model_key(name));
            let out = DOCS.catalog_search("objects", &key, 5).expect("objects");
            assert_eq!(out[0]["name"], *name);
        }
        assert!(
            s.get_catalog(Parameters(GetCatalogArgs {
                kind: "boats".to_owned(),
                query: None,
                limit: None
            }))
            .is_err()
        );
    }
}
