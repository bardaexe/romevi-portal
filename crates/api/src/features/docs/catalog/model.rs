// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The catalog's kinds and entries, as `catalog.json` holds them.

use std::collections::BTreeMap;

use serde_json::value::RawValue;
use serde_json::{Map, Value};

use super::animations::ClipDictionaries;
use super::objects::ObjectNames;

/// The kind whose entries are names only (`objects.txt`).
pub const OBJECTS: &str = "objects";
/// The kind of clip dictionaries and their clips (`animations.txt`).
pub const ANIMATIONS: &str = "animations";
/// The kinds the website lists as rows of names, 100 a page (`rows: 'names'` in
/// romevi-docs' `shared/catalog-kinds.ts`): the objects, the animations, and the kinds with no
/// pictures.
const NAME_ROWS: [&str; 6] = [
    OBJECTS,
    ANIMATIONS,
    "clothing",
    "styles",
    "weapon_attachments",
    "vehicle_parts",
];
/// The entry's list of what it fits (a weapon attachment's weapon specs, a vehicle part's
/// vehicles), searched with its names.
const FITS: &str = "fits";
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
    /// The entry in full, as compact JSON: parsed only for the few entries an answer shows. The
    /// catalog has tens of thousands, and parsed they take many times the memory.
    json: Box<str>,
    pub(super) name: Option<String>,
    pub(super) name_lower: String,
    pub(super) display_lower: String,
    /// Both hashes, lower case with `0x`.
    pub(super) hashes: [String; 2],
    pub(super) class: Option<String>,
    pub(super) character: Option<String>,
    pub(super) image: bool,
    /// Name, display name, class, both hashes and what it fits, lower case: what a query is
    /// found in.
    pub(super) text: String,
}

impl CatalogItem {
    fn new(value: &Value) -> Self {
        let field = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        let name = field("name");
        let fits = value
            .get(FITS)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str);
        let text = ["name", "display_name", "class", "hash", "joaat"]
            .iter()
            .filter_map(|key| value.get(*key).and_then(Value::as_str))
            .chain(fits)
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        Self {
            json: value.to_string().into_boxed_str(),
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
        }
    }

    /// The entry in full, as `catalog.json` has it.
    pub fn value(&self) -> Value {
        serde_json::from_str(&self.json).unwrap_or_default()
    }

    /// The fields a list shows.
    pub(super) fn row(&self) -> Value {
        let value = self.value();
        Value::Object(
            ROW_FIELDS
                .iter()
                .filter_map(|key| {
                    let field = value.get(*key)?;
                    // The name stays, null for an entry known by its key only.
                    (*key == "name" || !field.is_null()).then(|| ((*key).to_owned(), field.clone()))
                })
                .collect::<Map<_, _>>(),
        )
    }

    /// Its name as the kind's order sorts it: one without a name last.
    pub(super) fn sort_name(&self) -> &str {
        self.name.as_deref().unwrap_or("~")
    }

    /// The part of its address after `/catalog/<kind>/`: its name, or its key.
    pub fn slug(&self) -> String {
        self.name.clone().unwrap_or_else(|| {
            self.value()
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

pub struct Catalog {
    pub game_build: String,
    pub kinds: Vec<CatalogKind>,
    pub objects: ObjectNames,
    pub animations: ClipDictionaries,
}

impl Catalog {
    /// Reads `catalog.json` and the object names (with any keys that are not the names'
    /// hashes). Every list in `catalog.json` is a kind.
    pub fn parse(
        catalog: &str,
        objects: Option<&str>,
        object_keys: Option<&str>,
    ) -> Option<Catalog> {
        // One entry is parsed at a time: the whole file parsed at once takes many times its size.
        let data: BTreeMap<String, &RawValue> = serde_json::from_str(catalog).ok()?;
        let kinds = data
            .iter()
            .filter_map(|(name, list)| {
                let entries: Vec<&RawValue> = serde_json::from_str(list.get()).ok()?;
                let mut items = Vec::with_capacity(entries.len());
                for entry in entries {
                    let value: Value = serde_json::from_str(entry.get()).ok()?;
                    items.push(CatalogItem::new(&value));
                }
                (!items.is_empty()).then(|| CatalogKind {
                    name: name.clone(),
                    items,
                })
            })
            .collect();
        let odd = object_keys
            .and_then(|keys| serde_json::from_str(keys).ok())
            .unwrap_or_default();
        Some(Catalog {
            game_build: data
                .get("game_build")
                .and_then(|build| serde_json::from_str(build.get()).ok())
                .unwrap_or_default(),
            kinds,
            objects: objects
                .map(|objects| ObjectNames::new(objects, odd))
                .unwrap_or_default(),
            animations: ClipDictionaries::default(),
        })
    }

    /// The catalog with the clip dictionaries of `animations.txt`, when the docs site sent it.
    pub fn with_animations(mut self, animations: Option<&str>) -> Self {
        self.animations = animations.map(ClipDictionaries::new).unwrap_or_default();
        self
    }

    /// Every kind, by name, objects and animations last.
    pub fn kind_names(&self) -> Vec<&str> {
        let mut result: Vec<&str> = self.kinds.iter().map(|kind| kind.name.as_str()).collect();
        if !self.objects.is_empty() {
            result.push(OBJECTS);
        }
        if !self.animations.is_empty() {
            result.push(ANIMATIONS);
        }
        result
    }

    pub fn kind(&self, name: &str) -> Option<&CatalogKind> {
        self.kinds.iter().find(|kind| kind.name == name)
    }

    /// The rows a page of the kind holds when none are asked for.
    pub fn page_size(kind: &str) -> usize {
        if NAME_ROWS.contains(&kind) {
            NAMES_PAGE
        } else {
            CARDS_PAGE
        }
    }
}
