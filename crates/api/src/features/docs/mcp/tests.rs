// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The tools and prompts against the docs of the romevi-docs checkout.

use rmcp::handler::server::wrapper::Parameters;
use serde_json::Value;

use super::DocsServer;
use super::server::INSTRUCTIONS;
use super::tools::*;
use crate::features::docs::catalog::Filter;
use crate::features::docs::model::KINDS;
use crate::features::docs::render::{native_calls, native_calls_json, native_summary};
use crate::features::docs::{Library, for_tests, model_key};

fn server() -> DocsServer {
    DocsServer::new(Library::with(for_tests()))
}

#[test]
fn natives_have_one_spelling() {
    let docs = for_tests();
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
    let docs = for_tests();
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
    let [ingame, server_send, server_await] = native_calls(out);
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
    let [ingame, _, server_await] = native_calls(void);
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
    assert!(native_calls_json(refused).is_null());
    assert!(native_summary(&docs, refused).contains("It cannot be called"));
}

#[test]
fn a_class_comes_with_all_its_members() {
    let docs = for_tests();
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
        many.contains("ref:method/Player:SetHealth") && many.contains("ref:method/Ped:SetHealth"),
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
    let methods: Value = serde_json::from_str(&list("methods").expect("methods")).expect("json");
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
    let classes: Value = serde_json::from_str(&list("classes").expect("classes")).expect("json");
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
    let docs = for_tests();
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
    assert!(
        results.iter().all(|r| r["namespace"] == "ENTITY"
            && r["domain"] == "Entity"
            && r["documented"] == true)
    );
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
    let docs = for_tests();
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
        let key = format!("0x{:016X}", model_key(name));
        let filter = Filter {
            q: &key,
            ..Filter::default()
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
