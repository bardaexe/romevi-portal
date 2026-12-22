// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game catalog, as the docs site's `content/catalog` holds it (`files::Content`): a list
//! per kind in `catalog.json` (vehicles, weapons, weapon specs, peds, clothing, the blip and
//! marker kinds, and any kind added later), each in the order the website lists it, and the
//! objects' names in `objects.txt`, and the clip dictionaries with their clips in
//! `animations.txt`. An entry known by its key only
//! has a null name; its address is its key. One search serves the API's
//! catalog endpoint (`GET /api/v1/catalog/{kind}`) and the MCP tool `get_catalog`.
//!
//! Search covers the whole kind, with no minimum length: the name, the display name, the class
//! and both hashes. `0x` and 8 or 16 hex digits looks a key up exactly. Results rank an exact
//! name or display name first, then a name that starts with the query, then one that holds it,
//! then entries that hold every word, each by name; without a query, the kind's own order.

pub mod animations;
pub mod model;
pub mod objects;
pub mod search;

pub use animations::ClipDictionaries;
pub use model::{
    ANIMATIONS, CARDS_PAGE, Catalog, CatalogItem, CatalogKind, LONGEST, MOST_PAGE, NAMES_PAGE,
    OBJECTS,
};
pub use objects::ObjectNames;
pub use search::{Filter, Found};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::features::docs::hashes::{joaat, model_key};
    use crate::features::docs::links::SITE;
    use serde_json::{Value, json};

    const DATA: &str = r#"{
        "game_build": "test",
        "counts": {"vehicles": 3},
        "vehicles": [
            {"name": "zebra", "hash": "0x00000000000000AA", "joaat": "0x000000AA", "display_name": "Zebra Cab", "class": "VC_SEDAN", "image": "/catalog/vehicles/zebra.webp", "stats": {"Year": 1}},
            {"name": "apc", "hash": "0x00000000000000BB", "joaat": "0x000000BB", "display_name": "APC", "class": "VC_MILITARY"},
            {"name": "cab", "hash": "0x00000000000000CC", "joaat": "0x000000CC", "class": "VC_SEDAN"},
            {"name": null, "hash": "0x00000000000000DD", "joaat": "0x000000DD", "class": "VC_SEDAN"}
        ],
        "clothing": [
            {"name": "garment_s01_hatbucket_mr1_001_001", "hash": "0x11111111", "character": "Jason", "class": "Headwear"},
            {"name": "garment_s01_hatbucket_fr1_001_001", "hash": "0x22222222", "character": "Lucia", "class": "Headwear"},
            {"name": null, "hash": "0x05A365A9", "display_name": "Unnamed hats 0x05A365A9", "character": "Unknown", "class": "Headwear"}
        ]
    }"#;
    const NAMES: &str = "chair_a\nchair_b\nhighchair\nprop_table\ntable_chair_set\n";

    fn catalog() -> Catalog {
        Catalog::parse(DATA, Some(NAMES), None).expect("parses")
    }

    fn names(found: &Found<'_>) -> Vec<String> {
        found
            .rows(0, 100)
            .iter()
            .map(|entry| match entry {
                Value::String(text) => text.clone(),
                entry => entry["name"].as_str().unwrap_or("-").to_owned(),
            })
            .collect()
    }

    #[test]
    fn every_list_is_a_kind_and_objects_come_last() {
        let catalog = catalog();
        assert_eq!(catalog.kind_names(), ["clothing", "vehicles", "objects"]);
        assert_eq!(catalog.game_build, "test");
    }

    #[test]
    fn rows_are_the_list_form() {
        let catalog = catalog();
        let found = catalog.find("vehicles", &Filter::default()).expect("kind");
        let rows = found.rows(0, 1);
        assert_eq!(
            rows[0],
            json!({"name": "zebra", "hash": "0x00000000000000AA", "joaat": "0x000000AA", "display_name": "Zebra Cab", "class": "VC_SEDAN", "image": "/catalog/vehicles/zebra.webp"})
        );
        // A key-only entry keeps its null name.
        assert_eq!(found.rows(3, 1)[0]["name"], Value::Null);
        // The MCP form is the entry in full, with addresses.
        let entry = &found.entries(0, 1)[0];
        assert_eq!(entry["stats"]["Year"], 1);
        assert_eq!(entry["url"], format!("{SITE}/catalog/vehicles/zebra"));
        assert_eq!(
            entry["image"],
            format!("{SITE}/catalog/vehicles/zebra.webp")
        );
        assert_eq!(
            found.entries(3, 1)[0]["url"],
            format!("{SITE}/catalog/vehicles/0x00000000000000DD")
        );
    }

    #[test]
    fn a_picture_with_a_full_address_keeps_it() {
        let data = r#"{"clothing": [{"name": null, "hash": "0x11111111", "image": "https://pictures.example/clothing/11111111.webp"}]}"#;
        let catalog = Catalog::parse(data, None, None).expect("parses");
        let found = catalog.find("clothing", &Filter::default()).expect("kind");
        assert_eq!(
            found.entries(0, 1)[0]["image"],
            "https://pictures.example/clothing/11111111.webp"
        );
    }

    #[test]
    fn a_colour_row_carries_its_swatch_and_its_entry_its_links() {
        let data = r#"{
            "blip_colors": [
                {"name": "COLOR_OBJECTIVE", "hash": "0x0490DEB3", "swatch": "ff74a6ff", "class": "used by blips",
                 "stats": {"Styles and modifiers with it": ["BLIP_STYLE_RADIUS"]},
                 "links": {"Styles and modifiers with it": ["blip_styles/BLIP_STYLE_RADIUS"]}}
            ]
        }"#;
        let catalog = Catalog::parse(data, None, None).expect("parses");
        let found = catalog
            .find("blip_colors", &Filter::default())
            .expect("kind");
        assert_eq!(
            found.rows(0, 1)[0],
            json!({"name": "COLOR_OBJECTIVE", "hash": "0x0490DEB3", "class": "used by blips", "swatch": "ff74a6ff"})
        );
        let entry = &found.entries(0, 1)[0];
        assert_eq!(
            entry["links"]["Styles and modifiers with it"][0],
            "blip_styles/BLIP_STYLE_RADIUS"
        );
        assert_eq!(
            entry["url"],
            format!("{SITE}/catalog/blip_colors/COLOR_OBJECTIVE")
        );
    }

    #[test]
    fn without_a_query_the_kind_keeps_its_order() {
        let catalog = catalog();
        let all = catalog.find("vehicles", &Filter::default()).expect("kind");
        assert_eq!(names(&all), ["zebra", "apc", "cab", "-"]);
        assert!(catalog.find("boats", &Filter::default()).is_none());
    }

    #[test]
    fn a_query_of_any_length_ranks_exact_then_prefix_then_inside() {
        let catalog = catalog();
        let find = |query: &str| {
            names(
                &catalog
                    .find(
                        "vehicles",
                        &Filter {
                            q: query,
                            ..Filter::default()
                        },
                    )
                    .expect("kind"),
            )
        };
        // One letter: everything that holds it, names starting with it first.
        assert_eq!(find("c"), ["cab", "apc", "zebra", "-"]);
        assert_eq!(find("CAB"), ["cab", "zebra"]);
        // By display name, by class.
        assert_eq!(find("zebra cab"), ["zebra"]);
        assert_eq!(find("military"), ["apc"]);
        // Both hashes, exactly; part of one is found inside.
        assert_eq!(find("0x00000000000000bb"), ["apc"]);
        assert_eq!(find("0x000000CC"), ["cab"]);
        assert_eq!(find("0x0000000000"), ["apc", "cab", "zebra", "-"]);
        assert!(find("nothing").is_empty());
        // Every word somewhere.
        assert_eq!(find("sedan zebra"), ["zebra"]);
    }

    #[test]
    fn filters_narrow_by_class_character_and_picture() {
        let catalog = catalog();
        let find = |filter: Filter<'_>| {
            names(
                &catalog
                    .find(
                        if filter.character.is_some() {
                            "clothing"
                        } else {
                            "vehicles"
                        },
                        &filter,
                    )
                    .expect("kind"),
            )
        };
        assert_eq!(
            find(Filter {
                class: Some("VC_SEDAN"),
                ..Filter::default()
            }),
            ["zebra", "cab", "-"]
        );
        assert_eq!(
            find(Filter {
                pictures: true,
                ..Filter::default()
            }),
            ["zebra"]
        );
        assert_eq!(
            find(Filter {
                class: Some("VC_SEDAN"),
                q: "cab",
                ..Filter::default()
            }),
            ["cab", "zebra"]
        );
        assert_eq!(
            find(Filter {
                character: Some("Lucia"),
                ..Filter::default()
            }),
            ["garment_s01_hatbucket_fr1_001_001"]
        );
    }

    #[test]
    fn unnamed_clothing_is_found_by_its_hash_its_label_and_unknown() {
        let catalog = catalog();
        let find = |query: &'static str, character: Option<&'static str>| {
            let found = catalog
                .find(
                    "clothing",
                    &Filter {
                        q: query,
                        character,
                        ..Filter::default()
                    },
                )
                .expect("kind");
            found
                .entries(0, 10)
                .iter()
                .map(|entry| entry["url"].as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        };
        let page = format!("{SITE}/catalog/clothing/0x05A365A9");
        for (query, character) in [
            ("0x05a365a9", None),
            ("0x05A3", None),
            ("unnamed hats", None),
            ("", Some("Unknown")),
        ] {
            assert_eq!(
                find(query, character),
                std::slice::from_ref(&page),
                "{query}"
            );
        }
        // Named first, the key-only one last.
        assert_eq!(find("hats", None).len(), 1);
        assert_eq!(find("headwear", None).len(), 3);
        assert!(find("headwear", None)[2].ends_with("/0x05A365A9"));
        assert_eq!(Catalog::page_size("clothing"), NAMES_PAGE);
        assert_eq!(Catalog::page_size("vehicles"), CARDS_PAGE);
    }

    #[test]
    fn wardrobes_and_their_peds_reach_the_tool_but_not_the_rows() {
        let catalog = Catalog::parse(
            r#"{
                "peds": [
                    {"name": "g_m_y_guard_00", "hash": "0x000000000000000C", "joaat": "0x000000C0",
                     "wardrobe": {"items": 9, "outfits": 2, "picked": 1, "names": ["outfit_00", "0x459CAB43"]}}
                ],
                "clothing": [
                    {"name": null, "hash": "0x0EE1C578", "display_name": "Unnamed armortorso 0x0EE1C578", "character": "Other peds",
                     "class": "Armour", "peds": ["g_m_y_guard_00"], "peds_count": 1, "stats": {"Drawable": "armortorsomilitary_mr1_000"}},
                    {"name": null, "hash": "0x05A365A9", "display_name": "Unnamed hats 0x05A365A9", "character": "Unknown", "class": "Headwear"}
                ]
            }"#,
            None,
            None,
        )
        .expect("parses");
        let peds = catalog.find("peds", &Filter::default()).expect("peds");
        assert!(peds.rows(0, 1)[0].get("wardrobe").is_none());
        let ped = &peds.entries(0, 1)[0];
        assert_eq!(ped["wardrobe"]["names"][1], "0x459CAB43");
        assert_eq!(ped["wardrobe"]["outfits"], 2);
        let other = catalog
            .find(
                "clothing",
                &Filter {
                    character: Some("Other peds"),
                    ..Filter::default()
                },
            )
            .expect("clothing");
        assert_eq!(other.len(), 1);
        let item = &other.entries(0, 1)[0];
        assert_eq!(item["peds"][0], "g_m_y_guard_00");
        assert_eq!(item["peds_count"], 1);
        assert_eq!(item["stats"]["Drawable"], "armortorsomilitary_mr1_000");
        assert!(other.rows(0, 1)[0].get("peds").is_none());
    }

    #[test]
    fn objects_by_part_of_a_name_or_by_key() {
        let catalog = catalog();
        let find = |query: &str| {
            names(
                &catalog
                    .find(
                        OBJECTS,
                        &Filter {
                            q: query,
                            ..Filter::default()
                        },
                    )
                    .expect("objects"),
            )
        };
        assert_eq!(
            find(""),
            [
                "chair_a",
                "chair_b",
                "highchair",
                "prop_table",
                "table_chair_set"
            ]
        );
        assert_eq!(
            find("chair"),
            ["chair_a", "chair_b", "highchair", "table_chair_set"]
        );
        assert_eq!(find("chair_a"), ["chair_a"]);
        assert_eq!(find("t"), ["table_chair_set", "prop_table"]);
        assert_eq!(find("chair table"), ["table_chair_set"]);
        let key = format!("0x{:016X}", model_key("highchair"));
        assert_eq!(find(&key), ["highchair"]);
        let hash = format!("0x{:08x}", joaat("prop_table"));
        assert_eq!(find(&hash), ["prop_table"]);
        assert!(find("0x0000000000000001").is_empty());
        // Nothing has a class or a picture.
        assert!(
            catalog
                .find(
                    OBJECTS,
                    &Filter {
                        pictures: true,
                        ..Filter::default()
                    }
                )
                .expect("objects")
                .is_empty()
        );
        // The MCP form carries both keys.
        let entry = &catalog
            .find(
                OBJECTS,
                &Filter {
                    q: "highchair",
                    ..Filter::default()
                },
            )
            .expect("objects")
            .entries(0, 1)[0];
        assert_eq!(entry["hash"], key);
    }

    #[test]
    fn animations_by_part_of_a_dictionary_or_a_clip_or_by_either_hash() {
        const ANIMATION_LINES: &str =
            "a@wave\tbase wave_hello\t*\nb@sit\tidle sit_base\t+\nc@unread\n";
        let catalog = catalog().with_animations(Some(ANIMATION_LINES));
        assert_eq!(
            catalog.kind_names(),
            ["clothing", "vehicles", "objects", "animations"]
        );
        assert_eq!(Catalog::page_size(ANIMATIONS), NAMES_PAGE);
        let find = |query: &str| {
            let found = catalog
                .find(
                    ANIMATIONS,
                    &Filter {
                        q: query,
                        ..Filter::default()
                    },
                )
                .expect("animations");
            found
                .rows(0, MOST_PAGE)
                .iter()
                .map(|row| row["name"].as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(find(""), ["a@wave", "b@sit", "c@unread"]);
        // A name first, then a clip's name.
        assert_eq!(find("b"), ["b@sit", "a@wave"]);
        assert_eq!(find("hello"), ["a@wave"]);
        assert_eq!(find("sit idle"), ["b@sit"]);
        assert_eq!(find(&format!("0x{:08x}", joaat("c@unread"))), ["c@unread"]);
        assert_eq!(find(&format!("0x{:08X}", joaat("idle"))), ["b@sit"]);
        assert!(find("0x0000000000000001").is_empty());
        let found = catalog
            .find(
                ANIMATIONS,
                &Filter {
                    q: "a@wave",
                    ..Filter::default()
                },
            )
            .expect("animations");
        assert_eq!(
            found.rows(0, 1)[0],
            json!({"name": "a@wave", "clips": ["base", "wave_hello"], "scripts": true})
        );
        let entry = &found.entries(0, 1)[0];
        assert_eq!(entry["joaat"], format!("0x{:08X}", joaat("a@wave")));
        assert_eq!(entry["in_scripts"], true);
        assert_eq!(entry["more_clips"], false);
        assert_eq!(entry["url"], format!("{SITE}/catalog/animations?q=a@wave"));
    }

    #[test]
    fn objects_with_their_own_keys_carry_them() {
        let catalog = Catalog::parse(
            DATA,
            Some(NAMES),
            Some(r#"{"highchair": ["0x00000000000000EE", null]}"#),
        )
        .expect("parses");
        let found = catalog
            .find(
                OBJECTS,
                &Filter {
                    q: "0x00000000000000ee",
                    ..Filter::default()
                },
            )
            .expect("objects");
        assert_eq!(found.rows(0, 1)[0]["hash"], "0x00000000000000EE");
        assert_eq!(
            found.rows(0, 1)[0]["joaat"],
            format!("0x{:08X}", joaat("highchair"))
        );
        let plain = catalog
            .find(
                OBJECTS,
                &Filter {
                    q: "chair_a",
                    ..Filter::default()
                },
            )
            .expect("objects");
        assert_eq!(plain.rows(0, 1)[0], "chair_a");
    }

    #[test]
    fn attachments_and_parts_are_name_rows_found_by_what_they_fit() {
        let data = r#"{
            "weapon_attachments": [
                {"name": "weaponmod_rifle_muzzle_a", "hash": "0x000000A1", "class": "muzzle", "fits": ["weaponspec_rifle_default"]},
                {"name": "weaponmod_pistol_muzzle_a", "hash": "0x000000A2", "class": "muzzle", "fits": ["weaponspec_pistol_default"]}
            ],
            "vehicle_parts": [
                {"name": null, "hash": "0x000000B1", "display_name": "Unnamed wheels part 0x000000B1", "class": "wheels"}
            ]
        }"#;
        let catalog = Catalog::parse(data, None, None).expect("parses");
        assert_eq!(Catalog::page_size("weapon_attachments"), NAMES_PAGE);
        assert_eq!(Catalog::page_size("vehicle_parts"), NAMES_PAGE);
        let found = catalog
            .find(
                "weapon_attachments",
                &Filter {
                    q: "weaponspec_pistol",
                    ..Filter::default()
                },
            )
            .expect("kind");
        assert_eq!(names(&found), ["weaponmod_pistol_muzzle_a"]);
        // The full entry keeps the list.
        assert_eq!(
            found.entries(0, 1)[0]["fits"][0],
            "weaponspec_pistol_default"
        );
        let unnamed = catalog
            .find(
                "vehicle_parts",
                &Filter {
                    q: "unnamed wheels",
                    ..Filter::default()
                },
            )
            .expect("kind");
        assert_eq!(unnamed.rows(0, 1)[0]["name"], Value::Null);
    }

    #[test]
    fn styles_are_name_rows_found_by_their_label_and_kind() {
        let data = r#"{
            "styles": [
                {"name": null, "hash": "0x000000C1", "display_name": "Unnamed hair 0x000000C1", "class": "Hair", "stats": {"Category": "hair"}},
                {"name": null, "hash": "0x000000C2", "display_name": "Unnamed tattoochestlt 0x000000C2", "class": "Tattoos", "stats": {"Category": "tattoochestlt", "Zone": "Chest"}, "peds": ["a_ped"], "peds_count": 1}
            ]
        }"#;
        let catalog = Catalog::parse(data, None, None).expect("parses");
        assert_eq!(Catalog::page_size("styles"), NAMES_PAGE);
        let tattoos = catalog
            .find(
                "styles",
                &Filter {
                    class: Some("Tattoos"),
                    ..Filter::default()
                },
            )
            .expect("kind");
        assert_eq!(tattoos.rows(0, 10).len(), 1);
        // The full entry keeps its zone and its peds.
        assert_eq!(tattoos.entries(0, 1)[0]["stats"]["Zone"], "Chest");
        let by_label = catalog
            .find(
                "styles",
                &Filter {
                    q: "unnamed hair",
                    ..Filter::default()
                },
            )
            .expect("kind");
        assert_eq!(by_label.rows(0, 1)[0]["hash"], "0x000000C1");
    }
}
