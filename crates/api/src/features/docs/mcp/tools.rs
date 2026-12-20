// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The tools: search and read the guides, the reference, the natives and the catalog.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use super::DocsServer;
use crate::features::docs::catalog::Filter;
use crate::features::docs::links::SITE;
use crate::features::docs::model::{Docs, Entry, KINDS};
use crate::features::docs::render::{
    entry_signature, entry_summary, native_calls_json, native_summary, signature,
};

/// Search hits returned when the assistant does not say how many.
const DEFAULT_HITS: usize = 15;
/// The most search hits returned.
const MOST_HITS: usize = 50;
/// Natives or catalog items in one page when the assistant does not say how many.
const DEFAULT_PAGE: usize = 20;
/// The most natives or catalog items in one page.
const MOST_PAGE: usize = 100;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchDocsArgs {
    /// Words, a name (Player.Get, player:SetHealth, sv_maxclients, GET_ENTITY_COORDS) or a native's hash (0x…).
    pub query: String,
    /// Only guides for: owners, developers or players.
    pub audience: Option<String>,
    /// Only one kind: guide, class, function, method, property, hook, shape, reason, global, page, command, setting, convar, manifest, ace, principal or native.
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
    /// class, function, method, property, hook, shape, reason, global, page, command, setting, convar, manifest, ace or principal. For natives use list_namespaces and search_natives.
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
    /// vehicles, weapons, weapon_specs, peds, clothing, styles, objects, animations, blip_icons,
    /// blip_styles, blip_modifiers, blip_colors, marker_types, marker_colors, weapon_attachments
    /// or vehicle_parts.
    pub kind: String,
    /// A name, display name, class or hash (an entry known by its key only is found by its hash or
    /// its label, `Unnamed <category> 0x…`). Objects: part of a name, or a key (0x…). Animations:
    /// part of a dictionary's or a clip's name, or the JOAAT of either (0x…).
    pub query: Option<String>,
    /// How many results, at most 100 (default 20).
    pub limit: Option<u32>,
    /// Which page of results, each `limit` long (default 1).
    pub page: Option<u32>,
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}

fn limit(given: Option<u32>, default: usize, most: usize) -> usize {
    given.map_or(default, |limit| (limit as usize).clamp(1, most))
}

#[tool_router(vis = "pub(super)")]
impl DocsServer {
    #[tool(
        description = "Search ROME VI's documentation: guides (by part), reference entries and natives. Returns ranked results with an id (page:<path> for a guide, ref:<kind>/<name> for the reference), a title, the page's address and a snippet.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn search_docs(
        &self,
        Parameters(args): Parameters<SearchDocsArgs>,
    ) -> Result<String, String> {
        let audience = args
            .audience
            .as_deref()
            .filter(|audience| !audience.is_empty());
        if let Some(wanted) = audience
            && !["owners", "developers", "players"].contains(&wanted)
        {
            return Err(format!(
                "audience is owners, developers or players, not {wanted}"
            ));
        }
        let kind = args.kind.as_deref().filter(|kind| !kind.is_empty());
        let hits = self.docs.current().search(
            &args.query,
            audience,
            kind,
            limit(args.limit, DEFAULT_HITS, MOST_HITS),
        );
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
        let docs = self.docs.current();
        let Some(guide) = docs.guide(&args.path) else {
            let paths: Vec<&str> = docs
                .guides
                .iter()
                .map(|guide| {
                    if guide.path.is_empty() {
                        "index"
                    } else {
                        guide.path.as_str()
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
        description = "Get one reference entry by its id. A class or a group (ref:class/Player, ref:class/Thread) comes with every member: properties, functions, methods and hooks, each with its signature, description and example, and what it builds on. A member (ref:function/Player.Get, ref:method/Player:SetHealth, ref:property/Player.Name, ref:hook/Player.OnDied) comes with its signature, parameters, results and examples. Also shapes, reasons, commands, settings, manifest keys, ACEs and natives (ref:native/GET_ENTITY_COORDS). An id that was renamed finds the entry that took its place. A readable summary, then the entry as JSON (a class: the summary only).",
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
        let docs = self.docs.current();
        if let Some(native) = id.strip_prefix("ref:native/") {
            return Self::native_text(&docs, native);
        }
        if let Some(entry) = docs.entry(&id) {
            let text = Self::entry_text(&docs, entry);
            return Ok(match docs.renamed(&id) {
                Some(new_id) => format!("{id} is an older id of {new_id}.\n\n{text}"),
                None => text,
            });
        }
        // A bare name, or an id of the wrong kind: the one entry of that name, or the native.
        let name = raw.strip_prefix("ref:").map_or(raw, |rest| {
            rest.split_once('/').map_or(rest, |(_, name)| name)
        });
        match docs.named(name).as_slice() {
            [one] => Ok(Self::entry_text(&docs, one)),
            [] if docs.native(name).is_some() => Self::native_text(&docs, name),
            [] => Err(format!(
                "No reference entry {raw}. Search for it with search_docs: a name that is not in the reference does not exist."
            )),
            many => Err(format!(
                "{raw} names several entries: {}. Ask for one by its id.",
                many.iter()
                    .map(|entry| entry.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )),
        }
    }

    #[tool(
        description = "List every reference entry of a kind with its id and summary: class (classes, groups and value types), function, method, property, hook (each with its signature), shape, reason, global, page (the page's Nui object), command, setting, convar, manifest, ace or principal.",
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
            "commands" => "command",
            "settings" => "setting",
            "convars" => "convar",
            "aces" => "ace",
            "principals" => "principal",
            "manifest keys" | "manifest_keys" => "manifest",
            kind => kind,
        };
        if kind == "native" || kind == "natives" {
            return Err("There are thousands of natives: use list_namespaces, then search_natives with a namespace.".to_owned());
        }
        let docs = self.docs.current();
        let list: Vec<Value> = docs
            .entries
            .iter()
            .filter(|entry| entry.kind == kind)
            .map(|entry| {
                let mut item = json!({ "id": entry.id, "summary": entry.summary });
                if let Some(signature) = entry_signature(&docs, entry) {
                    item["signature"] = Value::String(signature);
                }
                if kind == "class"
                    && let Some(kind) = entry.value.get("kind")
                {
                    item["kind"] = kind.clone();
                }
                if let Some(status) = &entry.status {
                    item["status"] = Value::String(status.clone());
                }
                item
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
        let docs = self.docs.current();
        let found = docs.search_natives(
            &args.query,
            args.namespace.as_deref(),
            args.documented_only.unwrap_or(false),
            limit(args.limit, DEFAULT_PAGE, MOST_PAGE),
        );
        if found.is_empty() {
            return Ok(format!("No native matches \"{}\".", args.query));
        }
        let results: Vec<Value> = found
            .iter()
            .map(|&(i, _)| {
                let native = &docs.natives[i];
                let mut item = json!({
                    "name": native.name,
                    "domain": native.domain,
                    "hash": native.hash,
                    "namespace": native.namespace,
                    "confidence": native.confidence,
                    "documented": native.documented,
                    "refused": native.refused,
                    "signature": signature(native),
                    "calls": native_calls_json(native),
                });
                if let Some(examples) = native
                    .value
                    .get("examples")
                    .filter(|examples| examples.as_array().is_some_and(|list| !list.is_empty()))
                {
                    item["examples"] = examples.clone();
                }
                item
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
        Self::native_text(&self.docs.current(), &args.name_or_hash)
    }

    #[tool(
        description = "List the natives' domains (Entity, Ped, Vehicle…, called as Native.<Domain>.<NAME>) with the game's namespace for each, how many natives each has and how many are fully documented.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn list_namespaces(&self) -> String {
        let docs = self.docs.current();
        let list: Vec<Value> = docs
            .namespaces()
            .into_iter()
            .map(|(name, domain, count, documented)| json!({ "domain": domain, "namespace": name, "natives": count, "documented": documented }))
            .collect();
        pretty(&json!({ "game_build": docs.game_build, "domains": list }))
    }

    #[tool(
        description = "Look up the game catalog: vehicles, weapons, weapon_specs, peds, clothing, styles, objects, animations, blip_icons, blip_styles, blip_modifiers, blip_colors, marker_types, marker_colors, weapon_attachments or vehicle_parts, by name, display name, class or hash (any length; `0x` and 8 or 16 hex digits looks a key up exactly), a page at a time. Models (vehicles, peds, objects): `hash` is the 64-bit model key model natives take (pass the name, or Hash.Model(name)); `joaat` is the 32-bit name hash Hash.Of gives, which model natives don't take. Weapons: `hash` is the 32-bit key weapon natives take. Clothing (garments and costumes): `hash` is the 32-bit key, the JOAAT of the name (a garment's item key; a costume's outfit key, and its `stats.Elements` lists the garments it is made of); `character` says whose it is (Jason, Lucia, Both; Other peds for an item only other peds' wardrobes hold; Unknown); `class` is Tops, Footwear, Costumes and the like; `peds` lists the first peds whose wardrobe kits hold the item and `peds_count` how many do. Items the game holds no name for are known by their key only: `name` is null, `display_name` is a label (`Unnamed <category> 0x…`), `source` is `unnamed`, `stats.Drawable` the label of its model where known, and a script uses one by its `hash`; they come after the named ones. Peds: `wardrobe` holds `items` (the items of its wardrobe kit), `outfits` (how many), `picked` (how many of them the game may pick by itself for a ped of the model) and `names`, each outfit's name (`outfit_03`) or, where the game's data spells none, its 32-bit name hash; the ped's page (`url`) lists each outfit's pieces. Styles (hair, hair colours, facial hair and its colours, eyebrows and their colours, make-up, tattoos): `hash` is the 32-bit item key a skin's `pieces` take, as a garment's; `class` is the kind of style (Hair, Make-up, Tattoos…); `stats.Category` the item's category (its word, or its hash where no word is known), a tattoo's `stats.Zone` its body zone; `peds`/`peds_count` the peds whose wardrobe kits hold it; the game's names for styles are not known, so `name` is null and `display_name` a label (`Unnamed <category> 0x…`); a script adds one with player:SetSkin({ model = ..., pieces = { ..., hash } }). Blips and markers: `hash` is the 32-bit key, the JOAAT of the name, and natives take the name too. SET_BLIP_SPRITE takes a blip_icons hash (an icon, a sprite); BLIP_ADD_FOR_COORDS, BLIP_ADD_FOR_ENTITY, BLIP_ADD_FOR_RADIUS, _BLIP_ADD_FOR_STYLE and _BLIP_SET_STYLE a blip_styles hash; BLIP_ADD_MODIFIER and BLIP_REMOVE_MODIFIER a blip_modifiers hash (hidden, flash, pulse, half alpha, an overlay, a colour). A style's or modifier's `stats` give its parent, icon, colours and overlays, and `links` name those entries as `<kind>/<name or hash>`; blip_colors are the game's colour table, `swatch` the RGBA as 8 hex digits; marker_types are the three marker shapes with their models, marker_colors the colours the game's scripts give markers. Their entries whose name is not known have `name` null and are used by `hash`; they come after the named ones (blip_icons: those with a picture first). Animations: the game's clip dictionaries, found by part of a dictionary's or a clip's name or by the 32-bit JOAAT of either; each has its `name`, its `joaat`, its `clips` (their names), `in_scripts` (the game's own scripts name it) and `more_clips` (it holds more clips than listed); player:PlayAnimation(dictionary, clip, options) and ped:PlayAnimation take the two names. Weapon attachments: `hash` is the 32-bit key, the JOAAT of the name (weaponmod_ parts, weapondeco_ decorations, weaponkit_ kits); `class` is the slot (muzzle, sight, tint); `fits` lists the weapon specs whose list has it and `contents` a kit's attachments; player:GiveWeapon(spec, { attachments = { ... } }) and player:SetWeaponAttachments take the names or hashes. A weapon spec's `attachments` counts what its list takes. Vehicle parts: `hash` is the part key, the JOAAT of the part's own name without vehiclemod_ (a vehiclemod_ name, `stats.Item`, is the part's shop item, not the part); `class` is the slot; `stats.Level` a performance part's level; `fits` the models that carry it when few; vehicle:SetParts takes the names or hashes; parts with no known name have `name` null, a label, and are used by `hash`. A vehicle's `upgrades` lists its performance parts by slot, lowest level first (induction: by family, turbo or supercharger), and `parts` counts every part it carries; Vehicle.GetUpgrades(model) gives the same upgrades to a script. A query also finds an entry by what it fits. `total` in the answer counts what matched.",
        annotations(read_only_hint = true, open_world_hint = false)
    )]
    pub fn get_catalog(
        &self,
        Parameters(args): Parameters<GetCatalogArgs>,
    ) -> Result<String, String> {
        let docs = self.docs.current();
        let Some(catalog) = docs.catalog.as_ref() else {
            return Err("The game catalog is not published yet.".to_owned());
        };
        let kind = args.kind.trim().to_lowercase();
        let query = args.query.unwrap_or_default();
        let filter = Filter {
            q: &query,
            ..Filter::default()
        };
        let Some(found) = catalog.find(&kind, &filter) else {
            return Err(format!(
                "No catalog kind {kind}. The kinds: {}.",
                catalog.kind_names().join(", ")
            ));
        };
        let size = limit(args.limit, DEFAULT_PAGE, MOST_PAGE);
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
        let Some(native) = docs.native(query) else {
            return Err(format!(
                "No native {query}. Search for it with search_natives: a native that is not there does not exist in GTA VI."
            ));
        };
        let asked = query.trim().to_uppercase();
        let asked = asked.strip_prefix("REF:NATIVE/").unwrap_or(&asked);
        let older = native
            .aliases
            .iter()
            .find(|alias| alias.eq_ignore_ascii_case(asked));
        let note = older.map_or(String::new(), |alias| {
            format!(
                "{alias} is an older name of {}: search finds it, but a script calls the native {}.\n\n",
                native.name, native.name
            )
        });
        Ok(format!(
            "{note}{}\n```json\n{}\n```",
            native_summary(docs, native),
            pretty(&native.value)
        ))
    }

    /// A reference entry's answer: a class readable only (its members are all in it), anything
    /// else readable and then as JSON.
    fn entry_text(docs: &Docs, entry: &Entry) -> String {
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
}
