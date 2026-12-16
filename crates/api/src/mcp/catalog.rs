// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game catalog, as the docs site's `content/catalog` holds it (`docs::Content`): a list
//! per kind in `catalog.json` (vehicles, weapons, weapon specs, peds, clothing, the blip and
//! marker kinds, and any kind added later), each in the order the website lists it, and the
//! objects' names in `objects.txt`. An entry known by its key only
//! has a null name; its address is its key. One search serves the API's
//! catalog endpoint (`GET /api/v1/catalog/{kind}`) and the MCP tool `get_catalog`.
//!
//! Search covers the whole kind, with no minimum length: the name, the display name, the class
//! and both hashes. `0x` and 8 or 16 hex digits looks a key up exactly. Results rank an exact
//! name or display name first, then a name that starts with the query, then one that holds it,
//! then entries that hold every word, each by name; without a query, the kind's own order.

use std::collections::HashMap;

use serde_json::{Map, Value, json};

use super::docs::{SITE, encode_name, joaat, model_key};

/// The kind whose entries are names only (`objects.txt`).
pub const OBJECTS: &str = "objects";
/// The kinds the website lists as rows of names, 100 a page (`rows: 'names'` in
/// romevi-docs' `src/docs/catalog-kinds.ts`): the objects, and clothing, which has no pictures.
const NAME_ROWS: [&str; 2] = [OBJECTS, "clothing"];
/// Rows per page: 60 cards (2, 3 and 4 columns), 100 names.
pub const CARDS_PAGE: usize = 60;
pub const NAMES_PAGE: usize = 100;
/// The most rows one page may ask for.
pub const MOST_PAGE: usize = 100;
/// The longest query, class or character accepted.
pub const LONGEST: usize = 64;

/// The fields a list shows of an entry, in the website's order (`catalogRow` in
/// romevi-docs' `docs-build/generate.ts`).
const ROW_FIELDS: [&str; 8] = [
    "name",
    "hash",
    "joaat",
    "display_name",
    "class",
    "character",
    "image",
    "swatch",
];

pub struct CatalogItem {
    /// The entry in full, as `catalog.json` has it.
    pub value: Value,
    /// The fields a list shows.
    row: Value,
    name: Option<String>,
    name_lower: String,
    display_lower: String,
    /// Both hashes, lower case with `0x`.
    hashes: [String; 2],
    class: Option<String>,
    character: Option<String>,
    image: bool,
    /// Name, display name, class and both hashes, lower case: what a query is found in.
    text: String,
}

impl CatalogItem {
    fn new(value: Value) -> Self {
        let field = |k: &str| value.get(k).and_then(Value::as_str).map(str::to_owned);
        let name = field("name");
        let row = Value::Object(
            ROW_FIELDS
                .iter()
                .filter_map(|k| {
                    let v = value.get(*k)?;
                    // The name stays, null for an entry known by its key only.
                    (*k == "name" || !v.is_null()).then(|| ((*k).to_owned(), v.clone()))
                })
                .collect::<Map<_, _>>(),
        );
        let text = ["name", "display_name", "class", "hash", "joaat"]
            .iter()
            .filter_map(|k| value.get(*k).and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        Self {
            row,
            name_lower: name.as_deref().unwrap_or_default().to_lowercase(),
            display_lower: field("display_name").unwrap_or_default().to_lowercase(),
            hashes: [
                field("hash").unwrap_or_default().to_lowercase(),
                field("joaat").unwrap_or_default().to_lowercase(),
            ],
            class: field("class"),
            character: field("character"),
            image: field("image").is_some(),
            text,
            name,
            value,
        }
    }

    /// Its name as the kind's order sorts it: one without a name last.
    fn sort_name(&self) -> &str {
        self.name.as_deref().unwrap_or("~")
    }

    /// The part of its address after `/catalog/<kind>/`: its name, or its key.
    pub fn slug(&self) -> String {
        self.name.clone().unwrap_or_else(|| {
            self.value
                .get("hash")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned()
        })
    }
}

pub struct CatalogKind {
    pub name: String,
    pub items: Vec<CatalogItem>,
}

/// The objects' names, with their keys sorted for exact lookups. The names are held as one
/// text with each name's place in it, and the same text in lower case (ASCII lower case keeps
/// every byte where it is), rather than a string each: there are hundreds of thousands.
#[derive(Default)]
pub struct ObjectNames {
    text: String,
    lower: String,
    spans: Vec<(u32, u32)>,
    /// The few whose keys are not their names' hashes: model key, JOAAT.
    odd: HashMap<String, (String, Option<String>)>,
    by_key: Vec<(u64, u32)>,
    by_joaat: Vec<(u32, u32)>,
}

impl ObjectNames {
    fn new(source: &str, odd: HashMap<String, (String, Option<String>)>) -> Self {
        let mut text = String::with_capacity(source.len());
        let mut spans = Vec::new();
        for name in source.lines().map(str::trim).filter(|l| !l.is_empty()) {
            let start = u32::try_from(text.len()).unwrap_or(u32::MAX);
            text.push_str(name);
            let end = u32::try_from(text.len()).unwrap_or(u32::MAX);
            spans.push((start, end));
        }
        let lower = text.to_ascii_lowercase();
        let mut out = Self {
            text,
            lower,
            spans,
            odd,
            ..Self::default()
        };
        for i in 0..out.len() {
            let (key, hash) = out.keys(out.name(i));
            let i = u32::try_from(i).unwrap_or(u32::MAX);
            out.by_key.push((key, i));
            out.by_joaat.push((hash, i));
        }
        out.by_key.sort_unstable();
        out.by_joaat.sort_unstable();
        out
    }

    pub fn is_empty(&self) -> bool {
        self.spans.is_empty()
    }

    pub fn len(&self) -> usize {
        self.spans.len()
    }

    /// The `i`th name, as `objects.txt` spells it.
    pub fn name(&self, i: usize) -> &str {
        let (start, end) = self.spans[i];
        &self.text[start as usize..end as usize]
    }

    /// The `i`th name in lower case.
    fn lower(&self, i: usize) -> &str {
        let (start, end) = self.spans[i];
        &self.lower[start as usize..end as usize]
    }

    /// Every name, in the file's order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        (0..self.len()).map(|i| self.name(i))
    }

    fn keys(&self, name: &str) -> (u64, u32) {
        let parse = |s: &str| u64::from_str_radix(s.trim_start_matches("0x"), 16).ok();
        match self.odd.get(name) {
            Some((key, hash)) => (
                parse(key).unwrap_or_else(|| model_key(name)),
                hash.as_deref()
                    .and_then(parse)
                    .and_then(|h| u32::try_from(h).ok())
                    .unwrap_or_else(|| joaat(name)),
            ),
            None => (model_key(name), joaat(name)),
        }
    }

    /// `{name, hash, joaat}`: the MCP tool's form.
    fn entry(&self, i: usize) -> Value {
        let name = self.name(i);
        let (key, hash) = self.keys(name);
        json!({ "name": name, "hash": format!("0x{key:016X}"), "joaat": format!("0x{hash:08X}") })
    }

    /// The list's form: the name, or `{name, hash, joaat}` for one whose keys are not its
    /// name's hashes (the website's page files do the same).
    fn row(&self, i: usize) -> Value {
        if self.odd.contains_key(self.name(i)) {
            self.entry(i)
        } else {
            Value::String(self.name(i).to_owned())
        }
    }
}

pub struct Catalog {
    pub game_build: String,
    pub kinds: Vec<CatalogKind>,
    pub objects: ObjectNames,
}

/// What narrows a search; empty for the whole kind in its order.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filter<'a> {
    pub q: &'a str,
    pub class: Option<&'a str>,
    pub character: Option<&'a str>,
    /// Only entries with a picture.
    pub pictures: bool,
}

/// The entries a search found, best first.
pub enum Found<'a> {
    Items(&'a str, Vec<&'a CatalogItem>),
    Objects(&'a ObjectNames, Vec<usize>),
}

/// `0x` and 8 or 16 hex digits, lower case: a key to look up exactly.
fn exact_key(q: &str) -> Option<&str> {
    let hex = q.strip_prefix("0x")?;
    ((hex.len() == 8 || hex.len() == 16) && hex.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(hex)
}

impl Catalog {
    /// Reads `catalog.json` and the object names (with any keys that are not the names'
    /// hashes). Every list in `catalog.json` is a kind.
    pub fn parse(
        catalog: &str,
        objects: Option<&str>,
        object_keys: Option<&str>,
    ) -> Option<Catalog> {
        let data: Value = serde_json::from_str(catalog).ok()?;
        let kinds = data
            .as_object()?
            .iter()
            .filter_map(|(name, list)| {
                let items: Vec<CatalogItem> = list
                    .as_array()?
                    .iter()
                    .cloned()
                    .map(CatalogItem::new)
                    .collect();
                (!items.is_empty()).then(|| CatalogKind {
                    name: name.clone(),
                    items,
                })
            })
            .collect();
        let odd = object_keys
            .and_then(|k| serde_json::from_str(k).ok())
            .unwrap_or_default();
        Some(Catalog {
            game_build: data
                .get("game_build")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            kinds,
            objects: objects
                .map(|o| ObjectNames::new(o, odd))
                .unwrap_or_default(),
        })
    }

    /// Every kind, by name, objects last.
    pub fn kind_names(&self) -> Vec<&str> {
        let mut out: Vec<&str> = self.kinds.iter().map(|k| k.name.as_str()).collect();
        if !self.objects.is_empty() {
            out.push(OBJECTS);
        }
        out
    }

    pub fn kind(&self, name: &str) -> Option<&CatalogKind> {
        self.kinds.iter().find(|k| k.name == name)
    }

    /// The rows a page of the kind holds when none are asked for.
    pub fn page_size(kind: &str) -> usize {
        if NAME_ROWS.contains(&kind) {
            NAMES_PAGE
        } else {
            CARDS_PAGE
        }
    }

    /// Every entry of `kind` the filter lets through, best first; `None` for no such kind.
    pub fn find<'a>(&'a self, kind: &str, filter: &Filter<'_>) -> Option<Found<'a>> {
        let q = filter.q.trim().to_lowercase();
        if kind == OBJECTS && !self.objects.is_empty() {
            return Some(Found::Objects(&self.objects, self.find_objects(&q, filter)));
        }
        let kind = self.kind(kind)?;
        let words: Vec<&str> = q.split_whitespace().collect();
        let key = exact_key(&q);
        let mut scored: Vec<(u16, &CatalogItem)> = kind
            .items
            .iter()
            .filter(|item| {
                filter
                    .class
                    .is_none_or(|c| item.class.as_deref() == Some(c))
                    && filter
                        .character
                        .is_none_or(|c| item.character.as_deref() == Some(c))
                    && (!filter.pictures || item.image)
            })
            .filter_map(|item| {
                if q.is_empty() {
                    return Some((0, item));
                }
                let score = if key.is_some() {
                    if item.hashes.contains(&q) { 1000 } else { 0 }
                } else if item.name_lower == q || item.display_lower == q {
                    1000
                } else if item.name_lower.starts_with(&q) || item.display_lower.starts_with(&q) {
                    600
                } else if item.text.contains(&q) {
                    400
                } else if words.len() > 1 && words.iter().all(|w| item.text.contains(w)) {
                    100
                } else {
                    0
                };
                (score > 0).then_some((score, item))
            })
            .collect();
        if !q.is_empty() {
            // Stable: equal scores and names keep the kind's order.
            scored.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| a.1.sort_name().cmp(b.1.sort_name()))
            });
        }
        Some(Found::Items(
            kind.name.as_str(),
            scored.into_iter().map(|(_, i)| i).collect(),
        ))
    }

    fn find_objects(&self, q: &str, filter: &Filter<'_>) -> Vec<usize> {
        let o = &self.objects;
        // Objects have no class, character or picture.
        if filter.class.is_some() || filter.character.is_some() || filter.pictures {
            return Vec::new();
        }
        if q.is_empty() {
            return (0..o.len()).collect();
        }
        if let Some(hex) = exact_key(q) {
            let mut out: Vec<usize> = if hex.len() == 16 {
                let Ok(key) = u64::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = o.by_key.partition_point(|(k, _)| *k < key);
                o.by_key[at..]
                    .iter()
                    .take_while(|(k, _)| *k == key)
                    .map(|(_, i)| *i as usize)
                    .collect()
            } else {
                let Ok(hash) = u32::from_str_radix(hex, 16) else {
                    return Vec::new();
                };
                let at = o.by_joaat.partition_point(|(h, _)| *h < hash);
                o.by_joaat[at..]
                    .iter()
                    .take_while(|(h, _)| *h == hash)
                    .map(|(_, i)| *i as usize)
                    .collect()
            };
            out.sort_unstable();
            return out;
        }
        let words: Vec<&str> = q.split_whitespace().collect();
        let (mut exact, mut prefix, mut inside, mut all) = (vec![], vec![], vec![], vec![]);
        for i in 0..o.len() {
            let name = o.lower(i);
            if name == q {
                exact.push(i);
            } else if name.starts_with(q) {
                prefix.push(i);
            } else if name.contains(q) {
                inside.push(i);
            } else if words.len() > 1 && words.iter().all(|w| name.contains(w)) {
                all.push(i);
            }
        }
        exact.extend(prefix);
        exact.extend(inside);
        exact.extend(all);
        exact
    }
}

impl Found<'_> {
    pub fn len(&self) -> usize {
        match self {
            Found::Items(_, list) => list.len(),
            Found::Objects(_, list) => list.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows from `start`, at most `count`: what the website's lists show.
    pub fn rows(&self, start: usize, count: usize) -> Vec<Value> {
        match self {
            Found::Items(_, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| i.row.clone())
                .collect(),
            Found::Objects(o, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| o.row(*i))
                .collect(),
        }
    }

    /// The entries from `start` in full, with their page's address and the picture's full
    /// address: what the MCP tool answers.
    pub fn entries(&self, start: usize, count: usize) -> Vec<Value> {
        match self {
            Found::Items(kind, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|item| {
                    let mut v = item.value.clone();
                    if let Some(o) = v.as_object_mut() {
                        o.insert(
                            "url".to_owned(),
                            Value::String(format!(
                                "{SITE}/catalog/{kind}/{}",
                                encode_name(&item.slug())
                            )),
                        );
                        if let Some(Value::String(image)) = o.get("image").cloned() {
                            o.insert("image".to_owned(), Value::String(format!("{SITE}{image}")));
                        }
                    }
                    v
                })
                .collect(),
            Found::Objects(o, list) => list
                .iter()
                .skip(start)
                .take(count)
                .map(|i| o.entry(*i))
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            .map(|r| match r {
                Value::String(s) => s.clone(),
                r => r["name"].as_str().unwrap_or("-").to_owned(),
            })
            .collect()
    }

    #[test]
    fn every_list_is_a_kind_and_objects_come_last() {
        let c = catalog();
        assert_eq!(c.kind_names(), ["clothing", "vehicles", "objects"]);
        assert_eq!(c.game_build, "test");
    }

    #[test]
    fn rows_are_the_list_form() {
        let c = catalog();
        let found = c.find("vehicles", &Filter::default()).expect("kind");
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
    fn a_colour_row_carries_its_swatch_and_its_entry_its_links() {
        let data = r#"{
            "blip_colors": [
                {"name": "COLOR_OBJECTIVE", "hash": "0x0490DEB3", "swatch": "ff74a6ff", "class": "used by blips",
                 "stats": {"Styles and modifiers with it": ["BLIP_STYLE_RADIUS"]},
                 "links": {"Styles and modifiers with it": ["blip_styles/BLIP_STYLE_RADIUS"]}}
            ]
        }"#;
        let c = Catalog::parse(data, None, None).expect("parses");
        let found = c.find("blip_colors", &Filter::default()).expect("kind");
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
        let c = catalog();
        let all = c.find("vehicles", &Filter::default()).expect("kind");
        assert_eq!(names(&all), ["zebra", "apc", "cab", "-"]);
        assert!(c.find("boats", &Filter::default()).is_none());
    }

    #[test]
    fn a_query_of_any_length_ranks_exact_then_prefix_then_inside() {
        let c = catalog();
        let find = |q: &str| {
            names(
                &c.find(
                    "vehicles",
                    &Filter {
                        q,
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
        let c = catalog();
        let f = |filter: Filter<'_>| {
            names(
                &c.find(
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
            f(Filter {
                class: Some("VC_SEDAN"),
                ..Filter::default()
            }),
            ["zebra", "cab", "-"]
        );
        assert_eq!(
            f(Filter {
                pictures: true,
                ..Filter::default()
            }),
            ["zebra"]
        );
        assert_eq!(
            f(Filter {
                class: Some("VC_SEDAN"),
                q: "cab",
                ..Filter::default()
            }),
            ["cab", "zebra"]
        );
        assert_eq!(
            f(Filter {
                character: Some("Lucia"),
                ..Filter::default()
            }),
            ["garment_s01_hatbucket_fr1_001_001"]
        );
    }

    #[test]
    fn unnamed_clothing_is_found_by_its_hash_its_label_and_unknown() {
        let c = catalog();
        let find = |q: &'static str, character: Option<&'static str>| {
            let found = c
                .find(
                    "clothing",
                    &Filter {
                        q,
                        character,
                        ..Filter::default()
                    },
                )
                .expect("kind");
            found
                .entries(0, 10)
                .iter()
                .map(|e| e["url"].as_str().unwrap_or_default().to_owned())
                .collect::<Vec<_>>()
        };
        let page = format!("{SITE}/catalog/clothing/0x05A365A9");
        for (q, character) in [
            ("0x05a365a9", None),
            ("0x05A3", None),
            ("unnamed hats", None),
            ("", Some("Unknown")),
        ] {
            assert_eq!(find(q, character), std::slice::from_ref(&page), "{q}");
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
        let c = Catalog::parse(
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
        let peds = c.find("peds", &Filter::default()).expect("peds");
        assert!(peds.rows(0, 1)[0].get("wardrobe").is_none());
        let ped = &peds.entries(0, 1)[0];
        assert_eq!(ped["wardrobe"]["names"][1], "0x459CAB43");
        assert_eq!(ped["wardrobe"]["outfits"], 2);
        let other = c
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
        let c = catalog();
        let find = |q: &str| {
            names(
                &c.find(
                    OBJECTS,
                    &Filter {
                        q,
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
            c.find(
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
        let entry = &c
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
    fn objects_with_their_own_keys_carry_them() {
        let c = Catalog::parse(
            DATA,
            Some(NAMES),
            Some(r#"{"highchair": ["0x00000000000000EE", null]}"#),
        )
        .expect("parses");
        let found = c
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
        let plain = c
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
}
