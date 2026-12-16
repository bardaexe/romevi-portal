// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! GTA VI's natives as the reference lists them, by name, older name and hash.

use std::collections::HashMap;

use serde_json::Value;

use super::{Docs, text_of};
use crate::features::docs::links::native_name;

pub struct Native {
    pub name: String,
    pub namespace: String,
    /// The domain it is called under: `Native.<domain>.<name>`.
    pub domain: String,
    pub hash: String,
    /// Older names: found by search and lookup, never callable.
    pub aliases: Vec<String>,
    pub confidence: String,
    pub documented: bool,
    pub refused: Option<String>,
    /// Its name and older names, lower case: what search looks in.
    pub(in crate::features::docs) key: String,
    pub value: Value,
}

/// The natives with their lookups.
pub struct Index {
    pub natives: Vec<Native>,
    /// By name and older name, upper case.
    pub by_name: HashMap<String, usize>,
    /// By hash without `0x`, upper case.
    pub by_hash: HashMap<String, usize>,
}

/// The domain a native is called under when the reference gives none: the namespace, its first
/// letter upper case.
fn domain_of(namespace: &str) -> String {
    let lower = namespace.to_lowercase();
    let mut chars = lower.chars();
    chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn native(value: &Value) -> Native {
    let name = text_of(value, "name");
    let aliases: Vec<String> = value
        .get("aliases")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|a| a.as_str().map(str::to_owned))
        .collect();
    let namespace = text_of(value, "namespace");
    let mut domain = text_of(value, "domain");
    if domain.is_empty() {
        domain = domain_of(&namespace);
    }
    Native {
        key: format!("{} {}", name, aliases.join(" ")).to_lowercase(),
        namespace,
        domain,
        hash: text_of(value, "hash"),
        confidence: text_of(value, "confidence"),
        documented: value
            .get("fully_documented")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        refused: value
            .get("refused")
            .and_then(Value::as_str)
            .map(str::to_owned),
        value: value.clone(),
        name,
        aliases,
    }
}

/// The reference's natives (`natives.entries`) with their lookups. A name wins over another
/// native's older name.
pub fn read(reference: &Value) -> Index {
    let natives: Vec<Native> = reference
        .get("natives")
        .and_then(|n| n.get("entries"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(native)
        .collect();
    let mut by_name = HashMap::new();
    let mut by_hash = HashMap::new();
    for (i, n) in natives.iter().enumerate() {
        by_name.insert(n.name.to_uppercase(), i);
    }
    for (i, n) in natives.iter().enumerate() {
        for a in &n.aliases {
            by_name.entry(a.to_uppercase()).or_insert(i);
        }
        by_hash.insert(n.hash.trim_start_matches("0x").to_uppercase(), i);
    }
    Index {
        natives,
        by_name,
        by_hash,
    }
}

impl Docs {
    /// A native by its name, an older name, or its hash (`0x…`, any case, leading zeros
    /// optional).
    pub fn native(&self, query: &str) -> Option<&Native> {
        let q = native_name(query).to_uppercase();
        let q = q.strip_prefix("REF:NATIVE/").unwrap_or(&q);
        if let Some(hex) = q.strip_prefix("0X")
            && !hex.is_empty()
            && hex.len() <= 16
            && hex.chars().all(|c| c.is_ascii_hexdigit())
        {
            return self
                .native_by_hash
                .get(&format!("{hex:0>16}"))
                .map(|&i| &self.natives[i]);
        }
        self.native_by_name.get(q).map(|&i| &self.natives[i])
    }

    /// Each namespace with its domain, how many natives it has and how many are documented.
    pub fn namespaces(&self) -> Vec<(String, String, usize, usize)> {
        let mut map: HashMap<(&str, &str), (usize, usize)> = HashMap::new();
        for n in &self.natives {
            let e = map.entry((&n.namespace, &n.domain)).or_default();
            e.0 += 1;
            if n.documented {
                e.1 += 1;
            }
        }
        let mut list: Vec<_> = map
            .into_iter()
            .map(|((ns, d), (c, doc))| (ns.to_owned(), d.to_owned(), c, doc))
            .collect();
        list.sort();
        list
    }
}
