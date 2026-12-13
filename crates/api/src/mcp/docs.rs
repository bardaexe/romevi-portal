//! The documentation the MCP server answers from, embedded at compile time (`build.rs`): the
//! guides, the reference (natives included) and the game catalog, parsed once on first use.
//!
//! Search ranks like the website's (`web/src/docs/search.ts`): the whole query as a title, then
//! as its start, then inside it, then every word somewhere, title words counting most.

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::Serialize;
use serde_json::{Value, json};

mod content {
    include!(concat!(env!("OUT_DIR"), "/docs_content.rs"));
}

pub const SITE: &str = "https://portal.romevi.net";

/// A guide: romevi-server's docs/site, or one of the portal's own pages.
pub struct Guide {
    /// `owners/install`; `` for the home page.
    pub path: String,
    pub title: String,
    pub description: String,
    pub audience: String,
    pub section: String,
    /// The Markdown after the front matter.
    pub body: &'static str,
}

impl Guide {
    pub fn url(&self) -> String {
        if self.path.is_empty() {
            format!("{SITE}/docs")
        } else {
            format!("{SITE}/docs/{}", self.path)
        }
    }

    /// The resource address: `romevi://docs/owners/install`, `romevi://docs/index` for home.
    pub fn uri(&self) -> String {
        format!(
            "romevi://docs/{}",
            if self.path.is_empty() {
                "index"
            } else {
                &self.path
            }
        )
    }
}

/// A part of a guide under an `##`/`###` heading, for search.
struct Part {
    guide: usize,
    heading: String,
    anchor: String,
    text: String,
}

/// A reference entry other than a native.
pub struct Entry {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub summary: String,
    pub status: Option<String>,
    text: String,
    pub value: Value,
}

pub struct Native {
    pub name: String,
    pub namespace: String,
    pub hash: String,
    pub pascal: Option<String>,
    pub aliases: Vec<String>,
    pub confidence: String,
    pub documented: bool,
    pub refused: Option<String>,
    key: String,
    pub value: Value,
}

pub struct CatalogItem {
    pub value: Value,
    name: Option<String>,
    key: String,
}

pub struct Catalog {
    pub game_build: String,
    pub kinds: Vec<(String, Vec<CatalogItem>)>,
    pub objects: Vec<&'static str>,
    object_keys: HashMap<String, (String, Option<String>)>,
}

pub struct Docs {
    pub guides: Vec<Guide>,
    parts: Vec<Part>,
    pub entries: Vec<Entry>,
    by_id: HashMap<String, usize>,
    pub natives: Vec<Native>,
    native_by_name: HashMap<String, usize>,
    native_by_hash: HashMap<String, usize>,
    pub game_build: String,
    pub commit: Option<String>,
    pub catalog: Option<Catalog>,
}

pub static DOCS: LazyLock<Docs> = LazyLock::new(Docs::load);

/// GitHub's heading ids: lower case, punctuation dropped, spaces to hyphens.
pub fn slugify(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || *c == '-' || *c == '_')
        .map(|c| if c.is_whitespace() { '-' } else { c })
        .collect()
}

/// `owners/install.md` → `owners/install`; `owners/index.md` → `owners`; `index.md` → ``.
pub fn guide_path(file: &str) -> String {
    let path = file.strip_suffix(".md").unwrap_or(file);
    if path == "index" {
        String::new()
    } else {
        path.strip_suffix("/index").unwrap_or(path).to_owned()
    }
}

fn front_matter(source: &'static str) -> (HashMap<String, String>, &'static str) {
    let mut meta = HashMap::new();
    let Some(rest) = source.strip_prefix("---\n") else {
        return (meta, source);
    };
    let Some(end) = rest.find("\n---\n") else {
        return (meta, source);
    };
    for line in rest[..end].lines() {
        if let Some((k, v)) = line.split_once(':') {
            let v = v.trim();
            let v = v
                .strip_prefix('"')
                .and_then(|v| v.strip_suffix('"'))
                .unwrap_or(v);
            meta.insert(k.trim().to_owned(), v.to_owned());
        }
    }
    (meta, &rest[end + 5..])
}

/// Markdown to searchable text: code blocks dropped, link targets and emphasis marks removed.
fn plain(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut fenced = false;
    for line in markdown.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let mut rest = line;
        while let Some(start) = rest.find("](") {
            out.push_str(&rest[..start]);
            match rest[start..].find(')') {
                Some(end) => rest = &rest[start + end + 1..],
                None => {
                    rest = "";
                }
            }
        }
        out.push_str(rest);
        out.push(' ');
    }
    out.replace(['`', '*', '[', '|', '#'], "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn split_parts(guide: usize, body: &str) -> Vec<Part> {
    let mut parts = vec![Part {
        guide,
        heading: String::new(),
        anchor: String::new(),
        text: String::new(),
    }];
    let mut fenced = false;
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut buffer = String::new();
    for line in body.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        let heading = if fenced {
            None
        } else {
            line.strip_prefix("### ")
                .or_else(|| line.strip_prefix("## "))
                .or_else(|| line.strip_prefix("#### "))
        };
        if let Some(heading) = heading {
            if let Some(last) = parts.last_mut() {
                last.text = plain(&buffer);
            }
            buffer.clear();
            let text = heading.replace('`', "");
            let base = slugify(&text);
            let n = seen.entry(base.clone()).or_insert(0);
            let anchor = if *n == 0 {
                base.clone()
            } else {
                format!("{base}-{n}")
            };
            *n += 1;
            parts.push(Part {
                guide,
                heading: text,
                anchor,
                text: String::new(),
            });
        } else if !line.starts_with("# ") {
            buffer.push_str(line);
            buffer.push('\n');
        }
    }
    if let Some(last) = parts.last_mut() {
        last.text = plain(&buffer);
    }
    parts
}

fn text_of(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The 64-bit model key model natives take: MurmurHash3_x64_128 of the lowercase name, seed 0,
/// the first half.
pub fn model_key(name: &str) -> u64 {
    const C1: u64 = 0x87c3_7b91_1142_53d5;
    const C2: u64 = 0x4cf5_ad43_2745_937f;
    fn fmix(mut k: u64) -> u64 {
        k ^= k >> 33;
        k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
        k ^= k >> 33;
        k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
        k ^ (k >> 33)
    }
    let data = name.to_ascii_lowercase().into_bytes();
    let (mut h1, mut h2) = (0u64, 0u64);
    let blocks = data.len() / 16;
    let word = |bytes: &[u8]| {
        let mut buf = [0u8; 8];
        buf[..bytes.len()].copy_from_slice(bytes);
        u64::from_le_bytes(buf)
    };
    for i in 0..blocks {
        let k1 = word(&data[i * 16..i * 16 + 8]);
        let k2 = word(&data[i * 16 + 8..i * 16 + 16]);
        h1 ^= k1.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2);
        h1 = h1
            .rotate_left(27)
            .wrapping_add(h2)
            .wrapping_mul(5)
            .wrapping_add(0x52dc_e729);
        h2 ^= k2.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1);
        h2 = h2
            .rotate_left(31)
            .wrapping_add(h1)
            .wrapping_mul(5)
            .wrapping_add(0x3849_5ab5);
    }
    let tail = &data[blocks * 16..];
    if tail.len() > 8 {
        h2 ^= word(&tail[8..])
            .wrapping_mul(C2)
            .rotate_left(33)
            .wrapping_mul(C1);
    }
    if !tail.is_empty() {
        h1 ^= word(&tail[..tail.len().min(8)])
            .wrapping_mul(C1)
            .rotate_left(31)
            .wrapping_mul(C2);
    }
    let len = data.len() as u64;
    h1 ^= len;
    h2 ^= len;
    h1 = h1.wrapping_add(h2);
    h2 = h2.wrapping_add(h1);
    h1 = fmix(h1);
    h2 = fmix(h2);
    h1.wrapping_add(h2)
}

/// The 32-bit JOAAT name hash (FiveM's `GetHashKey`) of the lowercase name.
pub fn joaat(name: &str) -> u32 {
    let mut h: u32 = 0;
    for b in name.to_ascii_lowercase().bytes() {
        h = h.wrapping_add(u32::from(b));
        h = h.wrapping_add(h << 10);
        h ^= h >> 6;
    }
    h = h.wrapping_add(h << 3);
    h ^= h >> 11;
    h.wrapping_add(h << 15)
}

const CATALOG_KINDS: [&str; 4] = ["vehicles", "weapons", "weapon_specs", "peds"];

impl Docs {
    fn load() -> Docs {
        let mut guides = Vec::new();
        for (file, source, own) in content::GUIDES
            .iter()
            .map(|(f, s)| (*f, *s, false))
            .chain(content::OWN_PAGES.iter().map(|(f, s)| (*f, *s, true)))
        {
            let (meta, body) = front_matter(source);
            let get = |k: &str| meta.get(k).cloned().unwrap_or_default();
            guides.push(Guide {
                path: guide_path(file),
                title: get("title"),
                description: get("description"),
                audience: if own {
                    "all".to_owned()
                } else {
                    get("audience")
                },
                section: get("section"),
                body,
            });
        }
        // Sidebar order where _nav.yml gives one.
        if let Some(nav) = content::NAV.and_then(|n| serde_json::from_str::<Value>(n).ok()) {
            let mut order = Vec::new();
            for item in nav.as_array().into_iter().flatten() {
                if let Some(p) = item.get("path").and_then(Value::as_str) {
                    order.push(guide_path(p));
                }
                for s in item
                    .get("sections")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    for p in s
                        .get("pages")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some(p) = p.as_str() {
                            order.push(guide_path(p));
                        }
                    }
                }
            }
            guides.sort_by_key(|g| {
                order
                    .iter()
                    .position(|p| *p == g.path)
                    .unwrap_or(usize::MAX)
            });
        }
        let parts = guides
            .iter()
            .enumerate()
            .flat_map(|(i, g)| split_parts(i, g.body))
            .collect();

        let reference: Value = content::REFERENCE
            .and_then(|r| serde_json::from_str(r).ok())
            .unwrap_or_else(|| json!({}));
        let mut entries = Vec::new();
        for key in [
            "functions",
            "classes",
            "events",
            "commands",
            "settings",
            "convars",
            "manifest",
            "aces",
            "principals",
        ] {
            for value in reference
                .get(key)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let id = text_of(value, "id");
                let kind = id
                    .strip_prefix("ref:")
                    .and_then(|r| r.split('/').next())
                    .unwrap_or_default()
                    .to_owned();
                let name = value
                    .get("name")
                    .or_else(|| value.get("object"))
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                entries.push(Entry {
                    kind,
                    name,
                    summary: text_of(value, "summary"),
                    status: value
                        .get("status")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                    text: plain(&text_of(value, "description")),
                    value: value.clone(),
                    id,
                });
            }
        }
        let by_id = entries
            .iter()
            .enumerate()
            .map(|(i, e)| (e.id.clone(), i))
            .collect();

        let mut natives = Vec::new();
        let natives_json = reference.get("natives");
        for value in natives_json
            .and_then(|n| n.get("entries"))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let name = text_of(value, "name");
            let pascal = value
                .get("pascal_name")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let aliases: Vec<String> = value
                .get("aliases")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|a| a.as_str().map(str::to_owned))
                .collect();
            natives.push(Native {
                key: format!(
                    "{} {} {}",
                    name,
                    pascal.as_deref().unwrap_or_default(),
                    aliases.join(" ")
                )
                .to_lowercase(),
                namespace: text_of(value, "namespace"),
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
                pascal,
                aliases,
            });
        }
        let mut native_by_name = HashMap::new();
        let mut native_by_hash = HashMap::new();
        for (i, n) in natives.iter().enumerate() {
            native_by_name.insert(n.name.to_uppercase(), i);
            if let Some(p) = &n.pascal {
                native_by_name.entry(p.to_uppercase()).or_insert(i);
            }
            for a in &n.aliases {
                native_by_name.entry(a.to_uppercase()).or_insert(i);
            }
            native_by_hash.insert(n.hash.trim_start_matches("0x").to_uppercase(), i);
        }

        let source: Value = content::SOURCE
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default();
        Docs {
            guides,
            parts,
            entries,
            by_id,
            natives,
            native_by_name,
            native_by_hash,
            game_build: text_of(&reference, "game_build"),
            commit: source
                .get("commit")
                .and_then(Value::as_str)
                .map(str::to_owned),
            catalog: Self::load_catalog(),
        }
    }

    fn load_catalog() -> Option<Catalog> {
        let data: Value = serde_json::from_str(content::CATALOG?).ok()?;
        let mut kinds = Vec::new();
        for kind in CATALOG_KINDS {
            let items: Vec<CatalogItem> = data
                .get(kind)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|v| {
                    let name = v.get("name").and_then(Value::as_str).map(str::to_owned);
                    let key = ["name", "display_name", "hash", "joaat", "class"]
                        .iter()
                        .filter_map(|k| v.get(*k).and_then(Value::as_str))
                        .collect::<Vec<_>>()
                        .join(" ")
                        .to_lowercase();
                    CatalogItem {
                        value: v.clone(),
                        name,
                        key,
                    }
                })
                .collect();
            if !items.is_empty() {
                kinds.push((kind.to_owned(), items));
            }
        }
        let objects = content::OBJECTS
            .map(|o| o.lines().filter(|l| !l.is_empty()).collect())
            .unwrap_or_default();
        let object_keys = content::OBJECT_KEYS
            .and_then(|k| serde_json::from_str::<HashMap<String, (String, Option<String>)>>(k).ok())
            .unwrap_or_default();
        Some(Catalog {
            game_build: text_of(&data, "game_build"),
            kinds,
            objects,
            object_keys,
        })
    }

    /* Guides */

    /// A guide by `owners/install`, `owners/install.md`, `/docs/owners/install`, its full
    /// address or its resource address; `` or `index` for the home page.
    pub fn guide(&self, path: &str) -> Option<&Guide> {
        let mut p = path.trim();
        for prefix in [SITE, "romevi://docs", "/docs", "docs"] {
            p = p.strip_prefix(prefix).unwrap_or(p);
        }
        let p = p.split('#').next().unwrap_or_default().trim_matches('/');
        let p = guide_path(p);
        self.guides.iter().find(|g| g.path == p)
    }

    /* The reference */

    pub fn entry(&self, id: &str) -> Option<&Entry> {
        self.by_id.get(id).map(|&i| &self.entries[i])
    }

    /// A native by name, FiveM spelling, alias or hash (`0x…`, any case, leading zeros optional).
    pub fn native(&self, query: &str) -> Option<&Native> {
        let q = query.trim().to_uppercase();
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

    pub fn namespaces(&self) -> Vec<(String, usize, usize)> {
        let mut map: HashMap<&str, (usize, usize)> = HashMap::new();
        for n in &self.natives {
            let e = map.entry(&n.namespace).or_default();
            e.0 += 1;
            if n.documented {
                e.1 += 1;
            }
        }
        let mut list: Vec<_> = map
            .into_iter()
            .map(|(k, (c, d))| (k.to_owned(), c, d))
            .collect();
        list.sort();
        list
    }

    /* Search */

    pub fn search(
        &self,
        query: &str,
        audience: Option<&str>,
        kind: Option<&str>,
        limit: usize,
    ) -> Vec<Hit> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let words: Vec<&str> = q.split_whitespace().collect();
        let wants =
            |k: &str| kind.is_none_or(|want| want == k || (want == "guide" && k == "section"));
        let mut hits = Vec::new();
        if wants("guide") {
            for part in &self.parts {
                let guide = &self.guides[part.guide];
                if let Some(a) = audience
                    && guide.audience != a
                    && guide.audience != "all"
                {
                    continue;
                }
                let (title, detail, k) = if part.heading.is_empty() {
                    (&guide.title, &guide.description, "guide")
                } else {
                    (&part.heading, &guide.title, "section")
                };
                let score = score_text(&q, &words, title, detail, &part.text);
                if score > 0.0 {
                    let url = if part.anchor.is_empty() {
                        guide.url()
                    } else {
                        format!("{}#{}", guide.url(), part.anchor)
                    };
                    hits.push(Hit {
                        id: format!(
                            "page:{}",
                            if guide.path.is_empty() {
                                "index"
                            } else {
                                &guide.path
                            }
                        ),
                        kind: k.to_owned(),
                        title: if k == "section" {
                            format!("{} › {}", guide.title, part.heading)
                        } else {
                            guide.title.clone()
                        },
                        url,
                        snippet: snippet(&part.text, &words, detail),
                        score: score + if k == "guide" { 40.0 } else { 12.0 },
                    });
                }
            }
        }
        if audience.is_none_or(|a| a == "developers" || a == "owners") {
            for e in &self.entries {
                if !wants(&e.kind) {
                    continue;
                }
                let score = score_text(&q, &words, &e.name, &e.summary, &e.text);
                if score > 0.0 {
                    hits.push(Hit {
                        id: e.id.clone(),
                        kind: e.kind.clone(),
                        title: e.name.clone(),
                        url: ref_url(&e.id),
                        snippet: e.summary.replace('`', ""),
                        score: score + 25.0,
                    });
                }
            }
            if wants("native") {
                for n in self.search_natives(query, None, false, limit) {
                    let n = &self.natives[n.0];
                    hits.push(Hit {
                        id: format!("ref:native/{}", n.name),
                        kind: "native".to_owned(),
                        title: n.name.clone(),
                        url: format!("{SITE}/docs/natives/{}", n.name),
                        snippet: format!("{} · {} · {}", n.namespace, n.hash, signature(n)),
                        score: n_score(n, &q, &words) + 8.0,
                    });
                }
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.title.cmp(&b.title)));
        hits.truncate(limit);
        hits
    }

    /// Natives matching a query (name, spelling, alias, words, or a hash prefix), best first.
    pub fn search_natives(
        &self,
        query: &str,
        namespace: Option<&str>,
        documented_only: bool,
        limit: usize,
    ) -> Vec<(usize, f64)> {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut out: Vec<(usize, f64)> = self
            .natives
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                namespace.is_none_or(|ns| n.namespace.eq_ignore_ascii_case(ns))
                    && (!documented_only || n.documented)
            })
            .filter_map(|(i, n)| {
                let score = if q.is_empty() {
                    1.0
                } else {
                    n_score(n, &q, &words)
                };
                (score > 0.0).then_some((i, score))
            })
            .collect();
        out.sort_by(|a, b| {
            b.1.total_cmp(&a.1)
                .then(self.natives[a.0].name.cmp(&self.natives[b.0].name))
        });
        out.truncate(limit);
        out
    }

    /* The catalog */

    /// Entries of a catalog kind matching a query (name, display name, hash, class), or the
    /// first ones without a query. Objects: by name or by key.
    pub fn catalog_search(&self, kind: &str, query: &str, limit: usize) -> Option<Vec<Value>> {
        let catalog = self.catalog.as_ref()?;
        let q = query.trim().to_lowercase();
        if kind == "objects" {
            let hash = q
                .strip_prefix("0x")
                .filter(|h| h.chars().all(|c| c.is_ascii_hexdigit()));
            let keys = |name: &str| -> (String, String) {
                match catalog.object_keys.get(name) {
                    Some((key, j)) => (
                        key.clone(),
                        j.clone()
                            .unwrap_or_else(|| format!("0x{:08X}", joaat(name))),
                    ),
                    None => (
                        format!("0x{:016X}", model_key(name)),
                        format!("0x{:08X}", joaat(name)),
                    ),
                }
            };
            let mut out = Vec::new();
            for name in &catalog.objects {
                let found = match hash {
                    Some(h) => {
                        let (key, j) = keys(name);
                        key[2..].eq_ignore_ascii_case(&format!("{h:0>16}"))
                            || j[2..].eq_ignore_ascii_case(&format!("{h:0>8}"))
                    }
                    None => q.is_empty() || name.contains(&q),
                };
                if found {
                    let (key, j) = keys(name);
                    out.push(json!({ "name": name, "hash": key, "joaat": j }));
                    if out.len() >= limit {
                        break;
                    }
                }
            }
            return Some(out);
        }
        let (_, items) = catalog.kinds.iter().find(|(k, _)| k == kind)?;
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut scored: Vec<(f64, &CatalogItem)> = items
            .iter()
            .filter_map(|item| {
                if q.is_empty() {
                    return Some((1.0, item));
                }
                let name = item.name.as_deref().unwrap_or_default().to_lowercase();
                let score = if name == q {
                    1000.0
                } else if name.starts_with(&q) {
                    600.0
                } else if item.key.contains(&q) {
                    400.0
                } else if words.iter().all(|w| item.key.contains(w)) {
                    100.0
                } else {
                    0.0
                };
                (score > 0.0).then_some((score, item))
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
        Some(
            scored
                .into_iter()
                .take(limit)
                .map(|(_, item)| {
                    let mut v = item.value.clone();
                    let slug = item
                        .name
                        .clone()
                        .unwrap_or_else(|| text_of(&item.value, "hash"));
                    if let Some(o) = v.as_object_mut() {
                        o.insert(
                            "url".to_owned(),
                            Value::String(format!(
                                "{SITE}/docs/catalog/{kind}/{}",
                                encode_name(&slug)
                            )),
                        );
                        if let Some(Value::String(image)) = o.get("image").cloned() {
                            o.insert("image".to_owned(), Value::String(format!("{SITE}{image}")));
                        }
                    }
                    v
                })
                .collect(),
        )
    }
}

#[derive(Debug, Serialize)]
pub struct Hit {
    /// `ref:<kind>/<name>` for the reference, `page:<path>` for a guide.
    pub id: String,
    pub kind: String,
    pub title: String,
    pub url: String,
    pub snippet: String,
    #[serde(skip)]
    pub score: f64,
}

fn score_text(q: &str, words: &[&str], title: &str, detail: &str, text: &str) -> f64 {
    let t = title.to_lowercase();
    if t == q {
        return 1000.0;
    }
    if t.starts_with(q) {
        return 700.0 - t.len().min(200) as f64;
    }
    if t.contains(q) {
        return 500.0 - t.len().min(200) as f64;
    }
    let d = detail.to_lowercase();
    let x = text.to_lowercase();
    let mut score = 0.0;
    for w in words {
        if t.contains(w) {
            score += 60.0;
        } else if d.contains(w) {
            score += 20.0;
        } else if x.contains(w) {
            score += 8.0;
        } else {
            return 0.0;
        }
    }
    score
}

fn n_score(n: &Native, q: &str, words: &[&str]) -> f64 {
    let name = n.name.to_lowercase();
    let pascal = n.pascal.as_deref().unwrap_or_default().to_lowercase();
    if let Some(hex) = q.strip_prefix("0x")
        && !hex.is_empty()
        && hex.chars().all(|c| c.is_ascii_hexdigit())
    {
        let h = n.hash.to_lowercase();
        return if h == format!("0x{hex:0>16}") {
            1000.0
        } else if h[2..].starts_with(hex) {
            300.0
        } else {
            0.0
        };
    }
    let mut score = if name == q || pascal == q {
        1000.0
    } else if name.starts_with(q) || pascal.starts_with(q) {
        650.0 - name.len() as f64
    } else if n.key.contains(q) {
        450.0 - name.len() as f64
    } else {
        let squashed = name.replace('_', "");
        if words.iter().all(|w| {
            let w = w.replace('_', "");
            n.key.contains(&w) || squashed.contains(&w)
        }) {
            40.0 * words.len() as f64 - name.len() as f64 / 10.0
        } else {
            0.0
        }
    };
    if score > 0.0 {
        if n.documented {
            score += 6.0;
        }
        if n.refused.is_some() {
            score -= 20.0;
        }
    }
    score
}

fn snippet(text: &str, words: &[&str], fallback: &str) -> String {
    let lower = text.to_lowercase();
    let Some(at) = words.iter().filter_map(|w| lower.find(w)).min() else {
        return if fallback.is_empty() {
            text.chars().take(200).collect()
        } else {
            fallback.to_owned()
        };
    };
    let start = text[..at]
        .char_indices()
        .rev()
        .nth(60)
        .map_or(0, |(i, _)| i);
    let s: String = text[start..].chars().take(220).collect();
    format!("{}{s}…", if start > 0 { "…" } else { "" })
}

pub fn encode_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || "-_.~:@!$&'()*+,;=".contains(c) {
            out.push(c);
        } else {
            let mut buf = [0u8; 4];
            for b in c.encode_utf8(&mut buf).bytes() {
                out.push_str(&format!("%{b:02X}"));
            }
        }
    }
    out
}

/// `ref:function/SpawnPlayer` → its page on the website.
pub fn ref_url(id: &str) -> String {
    let rest = id.strip_prefix("ref:").unwrap_or(id);
    let (kind, name) = rest.split_once('/').unwrap_or((rest, ""));
    if kind == "native" {
        format!("{SITE}/docs/natives/{}", encode_name(name))
    } else {
        format!("{SITE}/docs/reference/{kind}/{}", encode_name(name))
    }
}

/// `int GET_ENTITY_HEALTH(Entity entity)`.
pub fn signature(n: &Native) -> String {
    let params: Vec<String> = n
        .value
        .get("params")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|p| format!("{} {}", text_of(p, "type"), text_of(p, "name")))
        .collect();
    format!(
        "{} {}({})",
        text_of(&n.value, "returns"),
        n.name,
        params.join(", ")
    )
}

/// How a server script calls a native.
pub fn lua_call(n: &Native) -> String {
    let mut args = vec![format!("'{}'", n.name)];
    for p in n
        .value
        .get("params")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        args.push(text_of(p, "name"));
    }
    if text_of(&n.value, "returns") == "void" {
        format!("InvokeNative(player, {})", args.join(", "))
    } else {
        format!(
            "local result = AwaitNative(player, {})  -- inside CreateThread",
            args.join(", ")
        )
    }
}

/// A native, readable: signature, how to call it, its parameters and examples.
pub fn native_summary(n: &Native) -> String {
    let mut s = format!(
        "# {}\n\n{} native, hash {}. Name known by: {}{}.{}\n\n```c\n{}\n```\n\nFrom a server script (it runs in that player's game; -1 for every player):\n\n```lua\n{}\n```\n",
        n.name,
        n.namespace,
        n.hash,
        n.confidence,
        if n.documented {
            ", fully documented"
        } else {
            ""
        },
        match n.refused.as_deref() {
            Some("crash") => " Refused: it crashes the game, so ROME VI never runs it.",
            Some(_) => " Refused: it has no name, so ROME VI never runs it.",
            None => "",
        },
        signature(n),
        lua_call(n)
    );
    if let Some(p) = &n.pascal {
        s.push_str(&format!(
            "\nFiveM's spelling, which scripts may use too: `{p}`.\n"
        ));
    }
    if !n.aliases.is_empty() {
        s.push_str(&format!("Also named: {}.\n", n.aliases.join(", ")));
    }
    for e in n
        .value
        .get("examples")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        s.push_str(&format!(
            "\n## {}\n\n```lua\n{}\n```\n",
            text_of(e, "title"),
            text_of(e, "lua").trim_end()
        ));
    }
    s.push_str(&format!(
        "\nThese are GTA VI's natives (game build {}): a GTA V native of the same name may take other arguments.\nPage: {SITE}/docs/natives/{}\n",
        DOCS.game_build, n.name
    ));
    s
}

/// A reference entry, readable: what the website's page says, in Markdown.
pub fn entry_summary(e: &Entry) -> String {
    let v = &e.value;
    let mut s = format!("# {} ({})\n\n{}\n", e.name, e.kind, e.summary);
    if let Some(status) = &e.status
        && status != "active"
        && status != "read"
    {
        s.push_str(&format!(
            "\nStatus: {}.\n",
            match status.as_str() {
                "refused" => "retired: the server refuses it",
                "ignored" => "ignored",
                "ignored-with-note" => "ignored, with a warning",
                other => other,
            }
        ));
    }
    let list = |key: &str| -> Vec<&Value> {
        v.get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .collect()
    };
    let strings = |key: &str| -> Vec<String> {
        list(key)
            .into_iter()
            .filter_map(|x| x.as_str().map(str::to_owned))
            .collect()
    };
    for key in ["sides", "contexts"] {
        let values = strings(key);
        if !values.is_empty() {
            s.push_str(&format!(
                "\n{}: {}.\n",
                if key == "sides" { "Runs in" } else { "Used in" },
                values.join(", ")
            ));
        }
    }
    for key in [
        "usage", "takes", "type", "default", "source", "ace", "console",
    ] {
        if let Some(x) = v.get(key).and_then(Value::as_str)
            && !x.is_empty()
        {
            s.push_str(&format!("{}: `{x}`\n", key[..1].to_uppercase() + &key[1..]));
        }
    }
    if let Some(live) = v.get("live").and_then(Value::as_bool) {
        s.push_str(if live {
            "Takes effect at once, while the server runs.\n"
        } else {
            "Takes effect on the next start.\n"
        });
    }
    if v.get("cancellable").and_then(Value::as_bool) == Some(true) {
        s.push_str("A handler refuses it with CancelEvent().\n");
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{description}\n"));
    }
    for (key, title) in [
        ("params", "Parameters"),
        ("args", "Handler arguments"),
        ("fields", "Fields"),
        ("options", "Options"),
    ] {
        let items = list(key);
        if items.is_empty() {
            continue;
        }
        s.push_str(&format!("\n## {title}\n\n"));
        for p in items {
            let optional = p.get("optional").and_then(Value::as_bool) == Some(true);
            let ty = p
                .get("type")
                .or_else(|| p.get("value"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            s.push_str(&format!(
                "- `{}`{}{}: {}\n",
                text_of(p, "name"),
                if ty.is_empty() {
                    String::new()
                } else {
                    format!(" ({ty})")
                },
                if optional { ", optional" } else { "" },
                text_of(p, "doc")
            ));
        }
    }
    let returns = list("returns");
    if !returns.is_empty() {
        s.push_str("\n## Returns\n\n");
        for r in returns {
            s.push_str(&format!(
                "- {}: {}\n",
                text_of(r, "type"),
                text_of(r, "doc")
            ));
        }
    }
    for e in list("examples") {
        s.push_str(&format!(
            "\n## {}\n\n```lua\n{}\n```\n",
            text_of(e, "title"),
            text_of(e, "lua").trim_end()
        ));
    }
    if let Some(example) = v.get("example").and_then(Value::as_str) {
        s.push_str(&format!("\nExample: `{example}`\n"));
    }
    let see = strings("see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s.push_str(&format!("\nPage: {}\n", ref_url(&e.id)));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_the_game() {
        assert_eq!(model_key("airbus"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(model_key("AIRBUS"), 0xEEBA_E6AD_3830_E800);
        assert_eq!(
            model_key("nm_33d_slod_children_am_fakeint_business_02_5m_lod_cln"),
            0x0011_3DDD_5CAD_8D6A
        );
        assert_eq!(joaat("airbus"), 0x4C80_EB0E);
    }

    #[test]
    fn paths_and_slugs() {
        assert_eq!(guide_path("owners/index.md"), "owners");
        assert_eq!(guide_path("index.md"), "");
        assert_eq!(guide_path("owners/install.md"), "owners/install");
        assert_eq!(
            slugify("6. Let a resource stop and start other resources"),
            "6-let-a-resource-stop-and-start-other-resources"
        );
        assert_eq!(
            ref_url("ref:event/romevi:playerDied"),
            "https://portal.romevi.net/docs/reference/event/romevi:playerDied"
        );
        assert_eq!(
            plain("See [`SpawnPlayer`](ref:function/SpawnPlayer) **now**.\n```lua\nx()\n```"),
            "See SpawnPlayer now."
        );
    }
}
