// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The documentation's MCP server at `/mcp`: read-only, no sign-in, Streamable HTTP
//! (`rmcp`, the official SDK), stateless so any instance answers any request. Tools search and
//! read the guides, the reference, the natives and the game catalog; the guides are resources
//! too; two prompts start common jobs. Everything comes from the docs the docs site publishes
//! (`content.rs`, `docs.rs`), read at the start and refreshed when the site changes; each call
//! answers from the docs in use when it starts. The caller rate-limits it (`limits.mcp`).

pub mod catalog;
pub mod content;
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

use self::docs::{
    Docs, KINDS, SITE, entry_signature, entry_summary, native_calls_json, native_summary, signature,
};

/// The most a request body may be: tool calls are small.
const BODY_LIMIT: usize = 64 * 1024;

const INSTRUCTIONS: &str = "ROME VI is a multiplayer platform for GTA VI. A resource is a folder with a \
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

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchDocsArgs {
    /// Words, a name (Player.Get, player:SetHealth, sv_maxclients, GET_ENTITY_COORDS) or a native's hash (0x…).
    pub query: String,
    /// Only guides for: owners, developers or players.
    pub audience: Option<String>,
    /// Only one kind: guide, class, function, method, property, hook, shape, reason, global, page, event, command, setting, convar, manifest, ace, principal or native.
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
    /// A reference id: ref:class/Player, ref:function/Player.Get, ref:method/Player:SetHealth, ref:property/Player.Name, ref:hook/Player.OnDied, ref:shape/PlayerHit, ref:command/ensure, ref:manifest/scripts, ref:native/GET_ENTITY_COORDS. A bare name works when only one entry has it (Player, Player.Get, player:SetHealth).
    pub id: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ListReferenceArgs {
    /// class, function, method, property, hook, shape, reason, global, page, event, command, setting, convar, manifest, ace or principal. For natives use list_namespaces and search_natives.
    pub kind: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchNativesArgs {
    /// A name (GET_ENTITY_COORDS), words (entity coords) or a hash (0x…). Empty with a namespace lists the namespace.
    pub query: String,
    /// Only this domain or namespace: Entity, Ped, Vehicle… (see list_namespaces).
    pub namespace: Option<String>,
    /// Only natives whose name is confirmed and whose parameters all have real names and types.
    pub documented_only: Option<bool>,
    /// How many results, at most 100 (default 20).
    pub limit: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetNativeArgs {
    /// The native's name (SET_ENTITY_HEALTH) or its hash (0x6B76DC1F3AE6E6A3).
    pub name_or_hash: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct GetCatalogArgs {
    /// vehicles, weapons, weapon_specs, peds, clothing, objects, blip_icons, blip_styles,
    /// blip_modifiers, blip_colors, marker_types or marker_colors.
    pub kind: String,
    /// A name, display name, class or hash (an entry known by its key only is found by its hash or
    /// its label, `Unnamed <category> 0x…`). Objects: part of a name, or a key (0x…).
    pub query: Option<String>,
    /// How many results, at most 100 (default 20).
    pub limit: Option<u32>,
    /// Which page of results, each `limit` long (default 1).
    pub page: Option<u32>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PortArgs {
    /// The FiveM resource: its fxmanifest.lua, client and server scripts and page pasted in, or what it does.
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
        let hits = docs::docs().search(&args.query, audience, kind, limit(args.limit, 15, 50));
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
        let docs = docs::docs();
        let Some(guide) = docs.guide(&args.path) else {
            let paths: Vec<&str> = docs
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
        description = "Get one reference entry by its id. A class or a group (ref:class/Player, ref:class/Thread) comes with every member: properties, functions, methods and hooks, each with its signature, description and example, and what it builds on. A member (ref:function/Player.Get, ref:method/Player:SetHealth, ref:property/Player.Name, ref:hook/Player.OnDied) comes with its signature, parameters, results and examples. Also shapes, reasons, events, commands, settings, manifest keys, ACEs and natives (ref:native/GET_ENTITY_COORDS). A readable summary, then the entry as JSON (a class: the summary only).",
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
        let docs = docs::docs();
        if let Some(native) = id.strip_prefix("ref:native/") {
            return Self::native_text(&docs, native);
        }
        if let Some(entry) = docs.entry(&id) {
            return Ok(Self::entry_text(&docs, entry));
        }
        // A bare name, or an id of the wrong kind: the one entry of that name, or the native.
        let name = raw
            .strip_prefix("ref:")
            .map_or(raw, |r| r.split_once('/').map_or(r, |(_, n)| n));
        match docs.named(name).as_slice() {
            [one] => Ok(Self::entry_text(&docs, one)),
            [] if docs.native(name).is_some() => Self::native_text(&docs, name),
            [] => Err(format!(
                "No reference entry {raw}. Search for it with search_docs: a name that is not in the reference does not exist."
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
        description = "List every reference entry of a kind with its id and summary: class (classes, groups and value types), function, method, property, hook (each with its signature), shape, reason, global, page (the page's Nui object), event, command, setting, convar, manifest, ace or principal.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn list_reference(
        &self,
        Parameters(args): Parameters<ListReferenceArgs>,
    ) -> Result<String, String> {
        let kind = args.kind.trim().to_lowercase();
        let kind = match kind.as_str() {
            "classes" | "groups" | "group" => "class",
            "functions" => "function",
            "methods" => "method",
            "properties" => "property",
            "hooks" => "hook",
            "shapes" => "shape",
            "reasons" => "reason",
            "globals" => "global",
            "pages" => "page",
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
        let docs = docs::docs();
        let list: Vec<Value> = docs
            .entries
            .iter()
            .filter(|e| e.kind == kind)
            .map(|e| {
                let mut v = json!({ "id": e.id, "summary": e.summary });
                if let Some(signature) = entry_signature(&docs, e) {
                    v["signature"] = Value::String(signature);
                }
                if kind == "class"
                    && let Some(k) = e.value.get("kind")
                {
                    v["kind"] = k.clone();
                }
                if let Some(status) = &e.status {
                    v["status"] = Value::String(status.clone());
                }
                v
            })
            .collect();
        if list.is_empty() {
            return Err(format!(
                "No reference kind {kind}. The kinds: {}.",
                KINDS.join(", ")
            ));
        }
        Ok(pretty(
            &json!({ "kind": kind, "count": list.len(), "entries": list }),
        ))
    }

    #[tool(
        description = "Search GTA VI's natives by name, words or hash, optionally in one domain or only fully documented ones. Returns each native's name, domain, hash, how sure the name is, its signature, its three call forms (ingame: Native.<Domain>.<NAME>(...) in an in-game function; server: player.Native.<Domain>.<NAME>(...), sent; server_await: player.Native.Await.<Domain>.<NAME>(...), waits for the result) and its examples.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn search_natives(
        &self,
        Parameters(args): Parameters<SearchNativesArgs>,
    ) -> Result<String, String> {
        if args.query.trim().is_empty() && args.namespace.is_none() {
            return Err("Give a query, a namespace, or both.".to_owned());
        }
        let docs = docs::docs();
        let found = docs.search_natives(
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
                let n = &docs.natives[i];
                let mut v = json!({
                    "name": n.name,
                    "domain": n.domain,
                    "hash": n.hash,
                    "namespace": n.namespace,
                    "confidence": n.confidence,
                    "documented": n.documented,
                    "refused": n.refused,
                    "signature": signature(n),
                    "calls": native_calls_json(n),
                });
                if let Some(examples) = n
                    .value
                    .get("examples")
                    .filter(|e| e.as_array().is_some_and(|a| !a.is_empty()))
                {
                    v["examples"] = examples.clone();
                }
                v
            })
            .collect();
        Ok(pretty(&json!({ "results": results })))
    }

    #[tool(
        description = "Get one native by name or hash: its domain, signature, its three call forms (Native.<Domain>.<NAME>(...) in an in-game function; player.Native.<Domain>.<NAME>(...) from the server, sent; player.Native.Await.<Domain>.<NAME>(...) from the server, waiting for the result), how sure its name is, and its examples, then the entry as JSON.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_native(
        &self,
        Parameters(args): Parameters<GetNativeArgs>,
    ) -> Result<String, String> {
        Self::native_text(&docs::docs(), &args.name_or_hash)
    }

    #[tool(
        description = "List the natives' domains (Entity, Ped, Vehicle…, called as Native.<Domain>.<NAME>) with the game's namespace for each, how many natives each has and how many are fully documented.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn list_namespaces(&self) -> String {
        let docs = docs::docs();
        let list: Vec<Value> = docs
            .namespaces()
            .into_iter()
            .map(|(name, domain, count, documented)| json!({ "domain": domain, "namespace": name, "natives": count, "documented": documented }))
            .collect();
        pretty(&json!({ "game_build": docs.game_build, "domains": list }))
    }

    #[tool(
        description = "Look up the game catalog: vehicles, weapons, weapon_specs, peds, clothing, objects, blip_icons, blip_styles, blip_modifiers, blip_colors, marker_types or marker_colors, by name, display name, class or hash (any length; `0x` and 8 or 16 hex digits looks a key up exactly), a page at a time. Models (vehicles, peds, objects): `hash` is the 64-bit model key model natives take (pass the name, or Hash.Model(name)); `joaat` is the 32-bit name hash Hash.Of gives, which model natives don't take. Weapons: `hash` is the 32-bit key weapon natives take. Clothing (garments and costumes): `hash` is the 32-bit key, the JOAAT of the name (a garment's item key; a costume's outfit key, and its `stats.Elements` lists the garments it is made of); `character` says whose it is (Jason, Lucia, Both; Other peds for an item only other peds' wardrobes hold; Unknown); `class` is Tops, Footwear, Costumes and the like; `peds` lists the first peds whose wardrobe kits hold the item and `peds_count` how many do. Items the game holds no name for are known by their key only: `name` is null, `display_name` is a label (`Unnamed <category> 0x…`), `source` is `unnamed`, `stats.Drawable` the label of its model where known, and a script uses one by its `hash`; they come after the named ones. Peds: `wardrobe` holds `items` (the items of its wardrobe kit), `outfits` (how many), `picked` (how many of them the game may pick by itself for a ped of the model) and `names`, each outfit's name (`outfit_03`) or, where the game's data spells none, its 32-bit name hash; the ped's page (`url`) lists each outfit's pieces. Blips and markers: `hash` is the 32-bit key, the JOAAT of the name, and natives take the name too. SET_BLIP_SPRITE takes a blip_icons hash (an icon, a sprite); BLIP_ADD_FOR_COORDS, BLIP_ADD_FOR_ENTITY, BLIP_ADD_FOR_RADIUS, _BLIP_ADD_FOR_STYLE and _BLIP_SET_STYLE a blip_styles hash; BLIP_ADD_MODIFIER and BLIP_REMOVE_MODIFIER a blip_modifiers hash (hidden, flash, pulse, half alpha, an overlay, a colour). A style's or modifier's `stats` give its parent, icon, colours and overlays, and `links` name those entries as `<kind>/<name or hash>`; blip_colors are the game's colour table, `swatch` the RGBA as 8 hex digits; marker_types are the three marker shapes with their models, marker_colors the colours the game's scripts give markers. Their entries whose name is not known have `name` null and are used by `hash`; they come after the named ones (blip_icons: those with a picture first). `total` in the answer counts what matched.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_catalog(
        &self,
        Parameters(args): Parameters<GetCatalogArgs>,
    ) -> Result<String, String> {
        let docs = docs::docs();
        let Some(catalog) = docs.catalog.as_ref() else {
            return Err("The game catalog is not published yet.".to_owned());
        };
        let kind = args.kind.trim().to_lowercase();
        let query = args.query.unwrap_or_default();
        let filter = catalog::Filter {
            q: &query,
            ..catalog::Filter::default()
        };
        let Some(found) = catalog.find(&kind, &filter) else {
            return Err(format!(
                "No catalog kind {kind}. The kinds: {}.",
                catalog.kind_names().join(", ")
            ));
        };
        let size = limit(args.limit, 20, 100);
        let page = args.page.unwrap_or(1).max(1) as usize;
        Ok(pretty(&json!({
            "kind": kind,
            "game_build": catalog.game_build,
            "total": found.len(),
            "page": page,
            "pages": found.len().div_ceil(size),
            "results": found.entries((page - 1).saturating_mul(size), size),
            "url": format!("{SITE}/catalog/{kind}"),
        })))
    }
}

impl DocsServer {
    fn native_text(docs: &Docs, query: &str) -> Result<String, String> {
        let Some(n) = docs.native(query) else {
            return Err(format!(
                "No native {query}. Search for it with search_natives: a native that is not there does not exist in GTA VI."
            ));
        };
        let asked = query.trim().to_uppercase();
        let asked = asked.strip_prefix("REF:NATIVE/").unwrap_or(&asked);
        let older = n.aliases.iter().find(|a| a.eq_ignore_ascii_case(asked));
        let note = older.map_or(String::new(), |a| {
            format!(
                "{a} is an older name of {}: search finds it, but a script calls the native {}.\n\n",
                n.name, n.name
            )
        });
        Ok(format!(
            "{note}{}\n```json\n{}\n```",
            native_summary(docs, n),
            pretty(&n.value)
        ))
    }

    /// A reference entry's answer: a class readable only (its members are all in it), anything
    /// else readable and then as JSON.
    fn entry_text(docs: &Docs, entry: &docs::Entry) -> String {
        if entry.kind == "class" {
            entry_summary(docs, entry)
        } else {
            format!(
                "{}\n```json\n{}\n```",
                entry_summary(docs, entry),
                pretty(&entry.value)
            )
        }
    }

    fn guide_body(path: &str) -> String {
        docs::docs()
            .guide(path)
            .map(|g| g.body.trim_start().to_owned())
            .unwrap_or_default()
    }
}

#[prompt_router]
impl DocsServer {
    #[prompt(
        name = "port_fivem_resource",
        description = "Port a FiveM resource to ROME VI's API: what each part becomes, checked against the reference, with the porting guide at hand."
    )]
    pub async fn port_fivem_resource(
        &self,
        Parameters(args): Parameters<PortArgs>,
    ) -> Vec<PromptMessage> {
        let text = format!(
            "Port this FiveM resource to ROME VI.\n\n\
A FiveM resource does not run on ROME VI as it is: port it by writing it again against ROME VI's API, the same \
behaviour in classes, groups and hooks. Never write a compatibility layer, a shim or wrappers that recreate FiveM's \
names.\n\n\
- A ROME VI resource is one program on the server: there are no client scripts, no `source` and no named server \
events. What a client script did goes to a class's method or hook (what the server keeps: health, armour, the \
weapon, positions, seats, buckets, doors), to `player.Native.<Domain>.<NAME>(...)` (one native in that player's \
game), to an in-game function (what must run in the game every frame) or to a page (anything shown).\n\
- A dot on a class or a group (`Player.Get(3)`), a colon on an object (`player:SetArmour(100)`), properties \
without a call (`player.Name`). Hooks hand their handler the object (`Player.OnDied(function(player, death) ... \
end)`), and every handler runs as a thread, so `Thread.Wait` and `:Await()` work in it.\n\
- Natives are called by the game's own name under their domain: `Native.<Domain>.<NAME>(...)` in an in-game \
function, `player.Native.<Domain>.<NAME>(...)` from the server (sent, returns nothing), \
`player.Native.Await.<Domain>.<NAME>(...)` from the server in a thread (waits for the result). There is no other \
spelling and no call by hash.\n\
- `fxmanifest.lua` becomes `manifest.lua` with only these keys: `scripts`, `files`, `dependencies`, `ui_page`, \
`ui_sites`, `description`, `author`, `version`. Any other key stops the resource.\n\
- Game names (models, weapons, clothing, blips, markers, animations, coordinates) are GTA VI's: look them up with get_catalog and never \
translate GTA V's.\n\n\
Look every name up before you use it: get_reference for a class (`ref:class/Player` gives every member with its \
example) or a member (`ref:method/Player:SetHealth`), get_native for a native (its domain, its arguments, its call \
forms). GTA VI's natives are not GTA V's. A name that is not in the reference does not exist: say so and leave that \
feature out. Cite reference ids.\n\n\
Give the new manifest.lua and every script in full, then list what moved to the server, what became in-game \
functions and pages, what was dropped and why, and what must be tested in the game.\n\n\
The porting guide ({SITE}/developers/porting):\n\n{}\n\nThe resource:\n\n{}",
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
            "Write a ROME VI resource that does this: {}\n\n\
- A resource is a folder with a `manifest.lua` and Lua 5.4 scripts that run on the server. The manifest lists \
them under `scripts` (`scripts {{ 'server.lua' }}`); its only other keys are `files`, `dependencies`, `ui_page`, \
`ui_sites`, `description`, `author` and `version`.\n\
- The API is classes and groups: a dot on a class or a group (`Player.Get(3)`, `Timer.Every(1000, fn)`), a colon \
on an object (`player:SetHealth(200)`), properties without a call (`player.Name`), hooks that take a handler \
(`Player.OnSpawned(function(player) ... end)`). Every handler runs as a thread, so `Thread.Wait` and \
`promise:Await()` work in it. A resource keeps its own data in tables keyed by the object.\n\
- What the server keeps (health, armour, weapons, positions, seats, buckets, doors) is changed with the class's \
methods. A native runs in one player's game: `player.Native.<Domain>.<NAME>(...)` sends it, \
`player.Native.Await.<Domain>.<NAME>(...)` waits for its result in a thread. What must run in the game every frame \
is an `InGameFunction`, where natives are `Native.<Domain>.<NAME>(...)`. Anything shown on screen is a page \
(`ui_page`, `Nui.Send`).\n\
- Look up every class, member and native you use (search_docs, get_reference, get_native) instead of assuming: \
get_reference of `ref:class/<Name>` gives every member with its example, and GTA VI's natives are not GTA V's. Game \
names (models, weapons, clothing, blips, markers) are GTA VI's: look them up with get_catalog. A name that is not in the reference does not \
exist. Cite reference ids.\n\
- Four spaces, single quotes, `local` for every variable.\n\n\
Give manifest.lua and the scripts in full, and how to install it: the folder in the server's `resources` folder \
and `ensure <name>` in server.cfg.\n\n\
Your first resource ({SITE}/developers/first-resource):\n\n{}",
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
            docs::docs()
                .guides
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
        let docs = docs::docs();
        let guide = request
            .uri
            .strip_prefix("romevi://docs/")
            .and_then(|path| docs.guide(path))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn server() -> DocsServer {
        docs::for_tests();
        DocsServer::new()
    }

    #[test]
    fn the_docs_load() {
        let docs = docs::for_tests();
        assert!(docs.guides.len() > 30, "guides: {}", docs.guides.len());
        assert!(docs.guides.iter().any(|g| g.path.is_empty()), "a home page");
        assert!(docs.entries.len() > 300, "entries: {}", docs.entries.len());
        assert!(docs.natives.len() > 5000, "natives: {}", docs.natives.len());
        assert!(docs.namespaces().len() > 40);
        // Every kind of schema 2 has entries, and the old ones are gone.
        for kind in KINDS {
            assert!(
                docs.entries.iter().any(|e| e.kind == kind),
                "no entry of kind {kind}"
            );
        }
        assert!(
            !docs
                .entries
                .iter()
                .any(|e| e.kind == "legacy" || e.kind == "ingame" || e.kind == "old_class"),
            "an old kind"
        );
        let get = docs.entry("ref:function/Player.Get").expect("Player.Get");
        assert_eq!(get.class.as_deref(), Some("Player"));
        assert_eq!(get.name, "Player.Get");
        let n = docs.native("GET_ENTITY_HEALTH").expect("native");
        assert_eq!(
            (n.namespace.as_str(), n.domain.as_str()),
            ("ENTITY", "Entity")
        );
    }

    #[test]
    fn nothing_returned_names_a_repository_file() {
        let docs = docs::for_tests();
        for e in &docs.entries {
            let json = e.value.to_string();
            assert!(!json.contains("\"defined_in\""), "{}", e.id);
            let text = entry_summary(&docs, e);
            for path in [
                "crates/",
                ".api.toml",
                "docs/api/",
                "docs/site/",
                "README.md",
            ] {
                assert!(!text.contains(path), "{} names {path}", e.id);
            }
        }
        for n in docs.natives.iter().take(50) {
            assert!(n.value.get("docs_page").is_none(), "{}", n.name);
        }
        for g in &docs.guides {
            assert!(
                !g.body.contains(".md)") && !g.body.contains(".md#"),
                "a relative link left in {}",
                g.path
            );
        }
    }

    #[test]
    fn search_finds_guides_reference_and_natives() {
        let docs = docs::for_tests();
        let hits = docs.search("Player.Get", None, None, 10);
        assert_eq!(hits[0].id, "ref:function/Player.Get");
        let hits = docs.search("player:SetHealth", None, None, 10);
        assert_eq!(hits[0].id, "ref:method/Player:SetHealth");
        let hits = docs.search("Player.SetHealth", None, Some("method"), 10);
        assert_eq!(hits[0].id, "ref:method/Player:SetHealth");
        let hits = docs.search("Player", None, Some("class"), 10);
        assert_eq!(hits[0].id, "ref:class/Player");
        let hits = docs.search("install", Some("owners"), Some("guide"), 10);
        assert!(
            hits.iter().any(|h| h.id == "page:owners/install"),
            "{hits:?}"
        );
        let hits = docs.search("entity health", None, Some("native"), 10);
        assert!(
            hits.iter().any(|h| h.title == "GET_ENTITY_HEALTH"),
            "{hits:?}"
        );
        assert!(hits.iter().all(|h| h.snippet.starts_with("Native.")));
        assert!(docs.search("", None, None, 10).is_empty());
    }

    #[test]
    fn natives_have_one_spelling() {
        let docs = docs::for_tests();
        // Another platform's spelling finds nothing.
        assert!(docs.native("GetEntityHealth").is_none());
        assert!(
            docs.search_natives("GetEntityHealth", None, false, 10)
                .is_empty()
        );
        // The game's name, whole or by words, and the domain as a filter.
        let found = docs.search_natives("GET_ENTITY_HEALTH", Some("Entity"), false, 5);
        assert_eq!(docs.natives[found[0].0].name, "GET_ENTITY_HEALTH");
        // An older name is found, and the answer says which name to call.
        let n = docs
            .natives
            .iter()
            .find(|n| {
                n.refused.is_none()
                    && n.aliases
                        .iter()
                        .any(|a| docs.native(a).is_some_and(|m| m.name == n.name))
            })
            .expect("a native with an older name");
        let alias = n.aliases[0].clone();
        let text = server()
            .get_native(Parameters(GetNativeArgs {
                name_or_hash: alias.clone(),
            }))
            .expect("by an older name");
        assert!(
            text.starts_with(&format!("{alias} is an older name of {}", n.name)),
            "{text}"
        );
    }

    #[test]
    fn a_native_gives_its_domain_call_forms_and_examples() {
        let docs = docs::for_tests();
        let s = server();
        let text = s
            .get_native(Parameters(GetNativeArgs {
                name_or_hash: "GET_ENTITY_HEALTH".to_owned(),
            }))
            .expect("GET_ENTITY_HEALTH");
        assert!(text.starts_with("# GET_ENTITY_HEALTH"), "{text}");
        assert!(text.contains("domain `Entity`"), "{text}");
        assert!(
            text.contains("local result = Native.Entity.GET_ENTITY_HEALTH(entity)"),
            "{text}"
        );
        assert!(
            text.contains("\nplayer.Native.Entity.GET_ENTITY_HEALTH(entity)\n"),
            "{text}"
        );
        assert!(
            text.contains("local result = player.Native.Await.Entity.GET_ENTITY_HEALTH(entity)"),
            "{text}"
        );
        assert!(text.contains("## Example: "), "{text}");
        assert!(!text.contains("docs_page"), "{text}");
        assert!(
            !text.contains("InvokeNative") && !text.contains("AwaitNative"),
            "{text}"
        );

        // A native that writes into a parameter: Native.Out, its value after the result.
        let out = docs
            .native("GET_CLOSEST_FIRE_POS")
            .expect("GET_CLOSEST_FIRE_POS");
        let [ingame, server_send, server_await] = docs::native_calls(out);
        assert_eq!(
            ingame,
            "local result, outPosition = Native.Fire.GET_CLOSEST_FIRE_POS(Native.Out('vector3'), coords)"
        );
        assert_eq!(
            server_send,
            "player.Native.Fire.GET_CLOSEST_FIRE_POS(Native.Out('vector3'), coords)"
        );
        assert!(server_await.starts_with("local result, outPosition = player.Native.Await.Fire."));

        // A void native assigns nothing.
        let void = docs
            .natives
            .iter()
            .find(|n| {
                n.refused.is_none()
                    && n.value["returns"] == "void"
                    && n.value["params"].as_array().is_some_and(|p| {
                        p.iter()
                            .all(|p| !p["type"].as_str().unwrap_or("").ends_with('*'))
                    })
            })
            .expect("a void native");
        let [ingame, _, server_await] = docs::native_calls(void);
        assert!(
            ingame.starts_with(&format!("Native.{}.", void.domain)),
            "{ingame}"
        );
        assert!(
            server_await.starts_with("player.Native.Await."),
            "{server_await}"
        );

        // search_natives gives the same: domain, call forms, examples.
        let found = s
            .search_natives(Parameters(SearchNativesArgs {
                query: "GET_ENTITY_HEALTH".to_owned(),
                namespace: None,
                documented_only: None,
                limit: Some(1),
            }))
            .expect("found");
        let found: Value = serde_json::from_str(&found).expect("json");
        let first = &found["results"][0];
        assert_eq!(first["domain"], "Entity");
        assert_eq!(
            first["calls"]["server_await"],
            "local result = player.Native.Await.Entity.GET_ENTITY_HEALTH(entity)"
        );
        assert_eq!(
            first["calls"]["ingame"],
            "local result = Native.Entity.GET_ENTITY_HEALTH(entity)"
        );
        assert_eq!(
            first["calls"]["server"],
            "player.Native.Entity.GET_ENTITY_HEALTH(entity)"
        );
        assert!(first["examples"][0]["lua"].is_string());

        // A refused native has no call forms.
        let refused = docs
            .natives
            .iter()
            .find(|n| n.refused.is_some())
            .expect("refused");
        assert!(docs::native_calls_json(refused).is_null());
        assert!(native_summary(&docs, refused).contains("It cannot be called"));
    }

    #[test]
    fn a_class_comes_with_all_its_members() {
        let docs = docs::for_tests();
        let s = server();
        let text = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:class/Player".to_owned(),
            }))
            .expect("Player");
        assert!(text.starts_with("# Player (class)"), "{text}");
        let class = docs.class("Player").expect("Player");
        for key in ["properties", "functions", "methods", "hooks"] {
            for m in class.value[key].as_array().expect("members") {
                let id = m["id"].as_str().expect("id");
                assert!(text.contains(&format!("`{id}`")), "{id} missing");
                for x in m["examples"].as_array().into_iter().flatten() {
                    let lua = x["lua"].as_str().expect("lua");
                    assert!(text.contains(lua.trim_end()), "{id}'s example missing");
                }
            }
        }
        assert!(text.contains("player:SetHealth("), "{text}");
        assert!(text.contains("Player.Get(id: integer): Player?"), "{text}");
        assert!(text.contains("player.Name: string"), "{text}");
        assert!(text.contains("Player.OnDied(function("), "{text}");
        assert!(text.contains("Page: https://docs.romevi.net/reference/class/Player"));
        assert!(
            !text.contains("```json"),
            "a class is answered readably only"
        );

        // A class built on another lists what it gets from it.
        let vehicle = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "Vehicle".to_owned(),
            }))
            .expect("Vehicle");
        assert!(vehicle.contains("## From Entity"), "{vehicle}");
        assert!(vehicle.contains("vehicle:GetPosition("), "{vehicle}");

        // A group and a value type.
        let thread = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:class/Thread".to_owned(),
            }))
            .expect("Thread");
        assert!(thread.starts_with("# Thread (group)"), "{thread}");
        let vector = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:class/Vector3".to_owned(),
            }))
            .expect("Vector3");
        assert!(vector.contains("## Calling it"), "{vector}");
        assert!(
            vector.contains("`Vector3 + Vector3` gives Vector3"),
            "{vector}"
        );
    }

    #[test]
    fn a_member_comes_with_its_examples() {
        let s = server();
        let entry = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:method/Player:SetHealth".to_owned(),
            }))
            .expect("Player:SetHealth");
        assert!(
            entry.starts_with("# Player:SetHealth (method of Player)"),
            "{entry}"
        );
        assert!(entry.contains("player:SetHealth(health"), "{entry}");
        assert!(entry.contains("## Example: "), "{entry}");
        assert!(entry.contains("`ref:class/Player`"), "{entry}");
        assert!(entry.contains("```json"), "{entry}");

        // Bare names, a colon or a dot either way, and an id of the wrong kind.
        for id in ["Player.Get", "player.get", "ref:method/Player.Get"] {
            let text = s
                .get_reference(Parameters(GetReferenceArgs { id: id.to_owned() }))
                .unwrap_or_else(|e| panic!("{id}: {e}"));
            assert!(
                text.starts_with("# Player.Get (function of Player)"),
                "{id}: {text}"
            );
        }
        assert!(
            s.get_reference(Parameters(GetReferenceArgs {
                id: "Player.SetHealth".to_owned()
            }))
            .is_ok()
        );
        // A short name of several members asks which.
        let many = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "SetHealth".to_owned(),
            }))
            .expect_err("several");
        assert!(
            many.contains("ref:method/Player:SetHealth")
                && many.contains("ref:method/Ped:SetHealth"),
            "{many}"
        );

        // The in-game one of a name that differs by side.
        let ingame = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:function/Nui.Send@ingame".to_owned(),
            }))
            .expect("Nui.Send@ingame");
        assert!(ingame.contains("inside an in-game function"), "{ingame}");
        // A hook says whether it asks.
        let asks = s
            .get_reference(Parameters(GetReferenceArgs {
                id: "ref:hook/Vehicle.OnEntering".to_owned(),
            }))
            .expect("Vehicle.OnEntering");
        assert!(asks.contains("It asks"), "{asks}");

        // The other kinds still answer, and a native through get_reference.
        for id in [
            "ref:shape/PlayerHit",
            "ref:command/ensure",
            "ref:manifest/scripts",
            "ref:native/GET_ENTITY_HEALTH",
        ] {
            assert!(
                s.get_reference(Parameters(GetReferenceArgs { id: id.to_owned() }))
                    .is_ok(),
                "{id}"
            );
        }
        // The old API is gone.
        assert!(
            s.get_reference(Parameters(GetReferenceArgs {
                id: "ref:function/SpawnPlayer".to_owned()
            }))
            .is_err()
        );
    }

    #[test]
    fn list_reference_takes_the_new_kinds() {
        let s = server();
        let list = |kind: &str| {
            s.list_reference(Parameters(ListReferenceArgs {
                kind: kind.to_owned(),
            }))
        };
        for kind in KINDS {
            let out = list(kind).unwrap_or_else(|e| panic!("{kind}: {e}"));
            let out: Value = serde_json::from_str(&out).expect("json");
            assert_eq!(out["kind"], kind);
            assert!(out["count"].as_u64().unwrap_or(0) > 0, "{kind}");
        }
        let methods: Value =
            serde_json::from_str(&list("methods").expect("methods")).expect("json");
        let set = methods["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .find(|e| e["id"] == "ref:method/Player:SetHealth")
            .expect("Player:SetHealth");
        assert!(
            set["signature"]
                .as_str()
                .expect("signature")
                .starts_with("player:SetHealth(")
        );
        let classes: Value =
            serde_json::from_str(&list("classes").expect("classes")).expect("json");
        assert!(
            classes["entries"]
                .as_array()
                .expect("entries")
                .iter()
                .any(|e| e["id"] == "ref:class/Thread" && e["kind"] == "group")
        );
        for old in ["legacy", "ingame", "native"] {
            assert!(list(old).is_err(), "{old}");
        }
    }

    #[test]
    fn tools_answer() {
        let docs = docs::for_tests();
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
        let hash = docs
            .native("GET_ENTITY_HEALTH")
            .expect("native")
            .hash
            .clone();
        assert!(docs.native(&hash.to_lowercase()).is_some(), "by hash");
        assert!(
            s.get_native(Parameters(GetNativeArgs {
                name_or_hash: "NOT_A_NATIVE".to_owned()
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
        assert!(results.iter().all(|r| r["namespace"] == "ENTITY"
            && r["domain"] == "Entity"
            && r["documented"] == true));
        let namespaces = s.list_namespaces();
        assert!(namespaces.contains("\"ENTITY\"") && namespaces.contains("\"Entity\""));
    }

    #[test]
    fn the_instructions_and_prompts_are_the_new_api() {
        for old in [
            "InvokeNative",
            "AwaitNative",
            "SpawnPlayer",
            "server_scripts",
            "FiveM",
            "docs/",
        ] {
            assert!(!INSTRUCTIONS.contains(old), "the instructions name {old}");
        }
        assert!(INSTRUCTIONS.contains("player.Native.Await.<Domain>.<NAME>"));
        assert!(INSTRUCTIONS.contains("scripts {"));
    }

    #[test]
    fn the_catalog_answers_when_present() {
        let docs = docs::for_tests();
        let s = server();
        let Some(catalog) = docs.catalog.as_ref() else {
            return;
        };
        if catalog.kind("weapons").is_some() {
            let out = s
                .get_catalog(Parameters(GetCatalogArgs {
                    kind: "weapons".to_owned(),
                    query: Some("pistol".to_owned()),
                    limit: Some(3),
                    page: None,
                }))
                .expect("weapons");
            assert!(out.contains("\"results\""));
        }
        // A ped with a wardrobe answers with its outfits' names.
        let ped = catalog.kind("peds").and_then(|k| {
            k.items
                .iter()
                .find(|i| i.value.get("wardrobe").is_some() && i.value["name"].is_string())
        });
        if let Some(ped) = ped {
            let name = ped.value["name"].as_str().unwrap_or_default();
            let out = s
                .get_catalog(Parameters(GetCatalogArgs {
                    kind: "peds".to_owned(),
                    query: Some(name.to_owned()),
                    limit: Some(1),
                    page: None,
                }))
                .expect("peds");
            let v: Value = serde_json::from_str(&out).expect("json");
            let wardrobe = &v["results"][0]["wardrobe"];
            assert_eq!(
                wardrobe["names"].as_array().map(Vec::len),
                wardrobe["outfits"].as_u64().map(|n| n as usize)
            );
        }
        if let Some(name) = catalog.objects.names().next() {
            let key = format!("0x{:016X}", docs::model_key(name));
            let filter = catalog::Filter {
                q: &key,
                ..catalog::Filter::default()
            };
            let out = catalog.find("objects", &filter).expect("objects");
            assert_eq!(out.entries(0, 5)[0]["name"], *name);
            // Pages of a one-letter search.
            let out = s
                .get_catalog(Parameters(GetCatalogArgs {
                    kind: "objects".to_owned(),
                    query: Some("a".to_owned()),
                    limit: Some(10),
                    page: Some(2),
                }))
                .expect("objects");
            let v: Value = serde_json::from_str(&out).expect("json");
            assert_eq!(v["page"], 2);
            assert_eq!(v["results"].as_array().map(Vec::len), Some(10));
            assert!(v["total"].as_u64().unwrap_or_default() > 1000);
        }
        assert!(
            s.get_catalog(Parameters(GetCatalogArgs {
                kind: "boats".to_owned(),
                query: None,
                limit: None,
                page: None,
            }))
            .is_err()
        );
    }
}
