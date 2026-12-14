//! The documentation the MCP server answers from, embedded at compile time (`build.rs`): the
//! guides, the reference (`schema_version` 2: classes and their members, natives included) and
//! the game catalog, parsed once on first use.
//!
//! Search ranks like the website's (`web/src/docs/search.ts`): the whole query as a title, then
//! as its start, then inside it, then every word somewhere, title words counting most.
//!
//! What is returned stands on its own: the reference's own repository paths (`defined_in`,
//! `docs_page`) are dropped, and a guide's links to other guides become the portal's addresses.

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
    /// The Markdown after the front matter, its links to other guides made absolute.
    pub body: String,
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

/// A reference entry other than a native: a class, one of its members, or an entry of another
/// kind (shape, event, command, setting...).
pub struct Entry {
    pub id: String,
    pub kind: String,
    /// What follows `ref:<kind>/`: `Player`, `Player.Get`, `Player:SetHealth`, `Nui.Send@ingame`.
    pub name: String,
    /// The class a function, method, property or hook belongs to.
    pub class: Option<String>,
    pub summary: String,
    pub status: Option<String>,
    text: String,
    pub value: Value,
}

/// The kinds of the reference, in the order `list_reference` names them.
pub const KINDS: [&str; 16] = [
    "class",
    "function",
    "method",
    "property",
    "hook",
    "shape",
    "reason",
    "global",
    "page",
    "event",
    "command",
    "setting",
    "convar",
    "manifest",
    "ace",
    "principal",
];

/// A class's lists of members, in the order a class's answer gives them.
const MEMBER_KEYS: [&str; 4] = ["properties", "functions", "methods", "hooks"];

/// Keys of the reference that name a file of the server's repository: never shown.
const PRIVATE_KEYS: [&str; 2] = ["defined_in", "docs_page"];

/// The value without the keys of `PRIVATE_KEYS`, at any depth.
fn public(value: &Value) -> Value {
    match value {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(k, _)| !PRIVATE_KEYS.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), public(v)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(public).collect()),
        other => other.clone(),
    }
}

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

/// A guide's links to other guides (`](manifest.md)`, `](../owners/install.md#ports)`), which
/// are relative to the guide's folder `dir`, as the portal's addresses. Other links stay.
pub fn absolute_links(body: &str, dir: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("](") {
        let (before, after) = rest.split_at(start + 2);
        out.push_str(before);
        rest = after;
        let Some(end) = rest.find(')') else {
            break;
        };
        let target = &rest[..end];
        let (file, anchor) = match target.split_once('#') {
            Some((f, a)) => (f, Some(a)),
            None => (target, None),
        };
        if file.ends_with(".md") && !file.contains(':') && !file.contains(' ') {
            let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
            for piece in file.split('/') {
                match piece {
                    "." | "" => {}
                    ".." => {
                        parts.pop();
                    }
                    p => parts.push(p),
                }
            }
            let path = guide_path(&parts.join("/"));
            out.push_str(SITE);
            out.push_str("/docs");
            if !path.is_empty() {
                out.push('/');
                out.push_str(&path);
            }
            if let Some(a) = anchor {
                out.push('#');
                out.push_str(a);
            }
        } else {
            out.push_str(target);
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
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

/// The 32-bit JOAAT name hash (`Hash.Of`) of the lowercase name.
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
            let dir = file.rsplit_once('/').map_or("", |(d, _)| d);
            let body = absolute_links(body, dir);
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
            .flat_map(|(i, g)| split_parts(i, &g.body))
            .collect();

        let reference: Value = content::REFERENCE
            .and_then(|r| serde_json::from_str(r).ok())
            .map(|r| public(&r))
            .unwrap_or_else(|| json!({}));
        let mut entries = Vec::new();
        let entry = |value: &Value, class: Option<&str>| -> Entry {
            let id = text_of(value, "id");
            let (kind, name) = id
                .strip_prefix("ref:")
                .and_then(|r| r.split_once('/'))
                .unwrap_or_default();
            Entry {
                kind: kind.to_owned(),
                name: name.to_owned(),
                class: class.map(str::to_owned),
                summary: text_of(value, "summary"),
                status: value
                    .get("status")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
                text: plain(&text_of(value, "description")),
                value: value.clone(),
                id: id.clone(),
            }
        };
        // Each class, then its members, so that a class's entries stay together.
        for class in reference
            .get("classes")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            entries.push(entry(class, None));
            let name = text_of(class, "name");
            for key in MEMBER_KEYS {
                for member in class
                    .get(key)
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    entries.push(entry(member, Some(&name)));
                }
            }
        }
        for key in [
            "shapes",
            "reasons",
            "globals",
            "page",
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
                entries.push(entry(value, None));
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
                // The rule of the domains: the namespace, first letter upper case.
                let lower = namespace.to_lowercase();
                let mut chars = lower.chars();
                domain = chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default();
            }
            natives.push(Native {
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
            });
        }
        let mut native_by_name = HashMap::new();
        let mut native_by_hash = HashMap::new();
        for (i, n) in natives.iter().enumerate() {
            native_by_name.insert(n.name.to_uppercase(), i);
        }
        for (i, n) in natives.iter().enumerate() {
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

    /// The entries a bare name means: `Player`, `Player.Get`, `player:SetHealth` (a dot or a
    /// colon either way), `sv_maxclients`; else the members of that short name (`SetHealth`).
    pub fn named(&self, name: &str) -> Vec<&Entry> {
        let want = name.trim().replace(':', ".").to_lowercase();
        if want.is_empty() {
            return Vec::new();
        }
        let exact: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|e| e.name.replace(':', ".").to_lowercase() == want)
            .collect();
        if !exact.is_empty() {
            return exact;
        }
        self.entries
            .iter()
            .filter(|e| {
                e.class.is_some()
                    && e.value
                        .get("name")
                        .and_then(Value::as_str)
                        .is_some_and(|n| n.eq_ignore_ascii_case(&want))
            })
            .collect()
    }

    /// A class by name.
    pub fn class(&self, name: &str) -> Option<&Entry> {
        self.entry(&format!("ref:class/{name}"))
    }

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
            // `Player:SetHealth` and `Player.SetHealth` find the same entry.
            let qn = q.replace(':', ".");
            let wn: Vec<&str> = qn.split_whitespace().collect();
            for e in &self.entries {
                if !wants(&e.kind) {
                    continue;
                }
                let title = e.name.replace(':', ".");
                let score = score_text(&qn, &wn, &title, &e.summary, &e.text);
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
                        snippet: format!("Native.{} · {} · {}", n.domain, n.hash, signature(n)),
                        score: n_score(n, &q, &words) + 8.0,
                    });
                }
            }
        }
        hits.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.title.cmp(&b.title)));
        hits.truncate(limit);
        hits
    }

    /// Natives matching a query (name, older name, words, or a hash prefix), best first.
    pub fn search_natives(
        &self,
        query: &str,
        namespace: Option<&str>,
        documented_only: bool,
        limit: usize,
    ) -> Vec<(usize, f64)> {
        let q = native_name(query).to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let mut out: Vec<(usize, f64)> = self
            .natives
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                namespace.is_none_or(|ns| {
                    let ns = ns.trim();
                    let ns = ns.strip_prefix("Native.").unwrap_or(ns);
                    n.namespace.eq_ignore_ascii_case(ns)
                }) && (!documented_only || n.documented)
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
    // One spelling: the game's name (or an older one), whole or by its words.
    let mut score = if name == q {
        1000.0
    } else if name.starts_with(q) {
        650.0 - name.len() as f64
    } else if n.key.contains(q) {
        450.0 - name.len() as f64
    } else if words.iter().all(|w| n.key.contains(w)) {
        40.0 * words.len() as f64 - name.len() as f64 / 10.0
    } else {
        0.0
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

/// A reference id → its address on the website, as the website makes it (`refUrl` in
/// `web/src/docs/names.ts`): a class's members are on the class's page under an anchor
/// (`ref:method/Player:SetHealth` → `…/class/Player#method-SetHealth`,
/// `ref:function/Nui.Send@ingame` → `…/class/Nui#function-Send-ingame`), the page's object on
/// `Nui`'s page, a native on its own page.
pub fn ref_url(id: &str) -> String {
    let rest = id.strip_prefix("ref:").unwrap_or(id);
    let (kind, name) = rest.split_once('/').unwrap_or((rest, ""));
    match kind {
        "native" => format!("{SITE}/docs/natives/{}", encode_name(name)),
        "page" => format!("{SITE}/docs/reference/class/Nui#page-{name}"),
        "function" | "method" | "property" | "hook" if name.contains(['.', ':']) => {
            let (path, side) = match name.split_once('@') {
                Some((p, s)) => (p, Some(s)),
                None => (name, None),
            };
            let (class, member) = path.split_once(['.', ':']).unwrap_or((path, ""));
            format!(
                "{SITE}/docs/reference/class/{}#{kind}-{member}{}",
                encode_name(class),
                side.map_or(String::new(), |s| format!("-{s}"))
            )
        }
        _ => format!("{SITE}/docs/reference/{kind}/{}", encode_name(name)),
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

/// The native's name in a query that may be written as a call (`Native.Entity.GET_ENTITY_HEALTH`,
/// `player.Native.Await.Entity.GET_ENTITY_HEALTH(player)`): the part after the last dot.
pub fn native_name(query: &str) -> &str {
    let q = query.trim();
    let q = q.split('(').next().unwrap_or(q).trim_end();
    if q.contains("Native.") || q.contains("native.") {
        q.rsplit('.').next().unwrap_or(q)
    } else {
        q
    }
}

/// What stands in for a parameter the native writes into (`Native.Out('vector3')`), or None
/// for one it reads.
fn out_argument(ty: &str) -> Option<&'static str> {
    let base = ty.strip_suffix('*')?;
    Some(match base.trim() {
        "const char" | "char" => return None,
        "float" => "Native.Out('float')",
        "BOOL" => "Native.Out('bool')",
        "Vector3" => "Native.Out('vector3')",
        "Entity" | "Ped" | "Vehicle" | "Object" | "Pickup" => "Native.Out('entity')",
        _ => "Native.Out()",
    })
}

/// The three ways to call a native: in an in-game function; from the server, sent; and from the
/// server, waiting for the result.
pub fn native_calls(n: &Native) -> [String; 3] {
    let mut args = Vec::new();
    let mut outs = Vec::new();
    for p in list(&n.value, "params") {
        let name = text_of(p, "name");
        match out_argument(&text_of(p, "type")) {
            Some(out) => {
                args.push(out.to_owned());
                outs.push(name);
            }
            None => args.push(name),
        }
    }
    let call = format!("{}.{}({})", n.domain, n.name, args.join(", "));
    let mut results = Vec::new();
    if text_of(&n.value, "returns") != "void" {
        results.push("result".to_owned());
    }
    results.extend(outs);
    let assign = if results.is_empty() {
        String::new()
    } else {
        format!("local {} = ", results.join(", "))
    };
    [
        format!("{assign}Native.{call}"),
        format!("player.Native.{call}"),
        format!("{assign}player.Native.Await.{call}"),
    ]
}

/// The call forms as JSON, for the tools' results: null for a native that cannot be called.
pub fn native_calls_json(n: &Native) -> Value {
    if n.refused.is_some() {
        return Value::Null;
    }
    let [ingame, server, server_await] = native_calls(n);
    json!({ "ingame": ingame, "server": server, "server_await": server_await })
}

/// A native, readable: its domain, signature, the three ways to call it, and its examples.
pub fn native_summary(n: &Native) -> String {
    let mut s = format!(
        "# {}\n\nA native of the domain `{}` (the game's namespace {}), hash {}. How sure its name is: {}{}.\n",
        n.name,
        n.domain,
        n.namespace,
        n.hash,
        n.confidence,
        if n.documented {
            "; fully documented"
        } else {
            "; its signature only"
        },
    );
    match n.refused.as_deref() {
        Some("crash") => {
            s.push_str("\nIt cannot be called: it crashes the game, so ROME VI never runs it.\n")
        }
        Some(_) => s.push_str(
            "\nIt cannot be called: it has no name yet, and a native is called by its name only.\n",
        ),
        None if n.name.starts_with('_') => s.push_str(
            "\nIts name starts with `_`: ROME VI proposes it while the game's real name is not proven. \
The underscore is part of the name. When the real name is proven, that becomes the name to call.\n",
        ),
        None => {}
    }
    s.push_str(&format!("\n```c\n{}\n```\n", signature(n)));
    if n.refused.is_none() {
        let [ingame, server, server_await] = native_calls(n);
        s.push_str(&format!(
            "\n## Calling it\n\n```lua\n-- In an in-game function: runs in that game, now\n{ingame}\n\
-- On the server: sent to that player's game; returns nothing, and works anywhere\n{server}\n\
-- On the server, in a thread: sent, and waits for the game's answer (up to 10 seconds)\n{server_await}\n```\n"
        ));
        let params = list(&n.value, "params");
        let types: Vec<String> = params.iter().map(|p| text_of(p, "type")).collect();
        if types
            .iter()
            .any(|t| ["Entity", "Ped", "Vehicle", "Object", "Pickup"].contains(&t.as_str()))
        {
            s.push_str(
                "\nWhere it takes an entity, give the game's handle or an API object: a `Vehicle`, `Ped`, \
`Object` or `Pickup` arrives as that game's entity, and a `Player` as that player's ped there.\n",
            );
        }
        if types.iter().any(|t| out_argument(t).is_some()) {
            s.push_str(
                "\n`Native.Out(kind)` stands in for each parameter the native writes into; what it wrote \
comes back after the native's own result, in the order of the parameters.\n",
            );
        }
    }
    if !n.aliases.is_empty() {
        s.push_str(&format!(
            "\nOlder names, which search finds but a script cannot call: {}.\n",
            n.aliases.join(", ")
        ));
    }
    for e in list(&n.value, "examples") {
        s.push_str(&example(e, "##"));
    }
    s.push_str(&format!(
        "\nThese are GTA VI's natives (game build {}): a GTA V native of the same name may take other \
arguments. Where a class has a method for the same thing (`player:SetHealth`, `vehicle:SetLocked`), \
use the method: the server keeps that state and every game agrees.\nPage: {SITE}/docs/natives/{}\n",
        DOCS.game_build, n.name
    ));
    s
}

/* The reference, readable */

fn list<'a>(v: &'a Value, key: &str) -> Vec<&'a Value> {
    v.get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .collect()
}

fn strings(v: &Value, key: &str) -> Vec<String> {
    list(v, key)
        .into_iter()
        .filter_map(|x| x.as_str().map(str::to_owned))
        .collect()
}

fn flag(v: &Value, key: &str) -> bool {
    v.get(key).and_then(Value::as_bool) == Some(true)
}

/// `Exists in server scripts and in in-game functions.`
fn sides_text(v: &Value) -> Option<String> {
    let sides: Vec<&str> = strings(v, "sides")
        .iter()
        .map(|s| match s.as_str() {
            "server" => "server scripts",
            "ingame" => "in-game functions",
            _ => "elsewhere",
        })
        .collect();
    (!sides.is_empty()).then(|| format!("Exists in {}.", sides.join(" and in ")))
}

/// The name a method's object goes by in a signature: `player` for `Player`.
pub fn receiver(class: &str) -> String {
    let mut chars = class.chars();
    chars
        .next()
        .map(|c| c.to_lowercase().chain(chars).collect())
        .unwrap_or_default()
}

/// `name?: type`, `...: any`.
fn param_text(p: &Value) -> String {
    let ty = text_of(p, "type");
    let name = if flag(p, "variadic") {
        "...".to_owned()
    } else {
        format!(
            "{}{}",
            text_of(p, "name"),
            if flag(p, "optional") { "?" } else { "" }
        )
    };
    if ty.is_empty() {
        name
    } else {
        format!("{name}: {ty}")
    }
}

fn params_text(v: &Value, key: &str) -> String {
    list(v, key)
        .into_iter()
        .map(param_text)
        .collect::<Vec<_>>()
        .join(", ")
}

/// `: boolean, reason?`, or nothing.
fn returns_text(v: &Value) -> String {
    let types: Vec<String> = list(v, "returns")
        .into_iter()
        .map(|r| text_of(r, "type"))
        .collect();
    if types.is_empty() {
        String::new()
    } else {
        format!(": {}", types.join(", "))
    }
}

/// How a member is written: `Player.Get(id: integer): Player?`,
/// `player:SetHealth(health: number): boolean, reason?`, `player.Name: string`,
/// `Player.OnDied(function(player: Player, death: PlayerDeath) end): Handler`.
pub fn member_signature(kind: &str, class: &str, class_kind: &str, v: &Value) -> String {
    let name = text_of(v, "name");
    match kind {
        "property" => {
            let owner = if class_kind == "group" {
                class.to_owned()
            } else {
                receiver(class)
            };
            format!("{owner}.{name}: {}", text_of(v, "type"))
        }
        "method" => format!(
            "{}:{name}({}){}",
            receiver(class),
            params_text(v, "params"),
            returns_text(v)
        ),
        "hook" => {
            let mut all: Vec<String> = list(v, "params").into_iter().map(param_text).collect();
            all.push(format!("function({}) end", params_text(v, "args")));
            format!("{class}.{name}({}): Handler", all.join(", "))
        }
        _ => format!(
            "{class}.{name}({}){}",
            params_text(v, "params"),
            returns_text(v)
        ),
    }
}

/// A member's signature from its entry.
pub fn entry_signature(e: &Entry) -> Option<String> {
    let class = e.class.as_deref()?;
    let class_kind = DOCS
        .class(class)
        .map(|c| text_of(&c.value, "kind"))
        .unwrap_or_default();
    Some(member_signature(&e.kind, class, &class_kind, &e.value))
}

fn example(e: &Value, level: &str) -> String {
    let mut s = format!(
        "\n{level} Example: {}\n\n```lua\n{}\n```\n",
        text_of(e, "title"),
        text_of(e, "lua").trim_end()
    );
    let page = text_of(e, "page");
    if !page.is_empty() {
        s.push_str(&format!(
            "\nIn the page:\n\n```js\n{}\n```\n",
            page.trim_end()
        ));
    }
    s
}

/// A list of parameters, arguments, fields or results under a heading.
fn items(title: &str, values: &[&Value], level: &str) -> String {
    if values.is_empty() {
        return String::new();
    }
    let mut s = format!("\n{level} {title}\n\n");
    for p in values {
        let name = text_of(p, "name");
        let ty = p
            .get("type")
            .or_else(|| p.get("value"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let doc = text_of(p, "doc");
        let mut line = if name.is_empty() {
            format!("- `{ty}`")
        } else if ty.is_empty() {
            format!("- `{name}`")
        } else {
            format!("- `{name}` ({ty})")
        };
        if flag(p, "optional") {
            line.push_str(", optional");
        }
        if flag(p, "variadic") {
            line.push_str(", any number");
        }
        if !doc.is_empty() {
            line.push_str(": ");
            line.push_str(&doc);
        }
        s.push_str(&line);
        s.push('\n');
    }
    s
}

/// What a function, method, property or hook says beyond its signature and summary.
fn member_body(kind: &str, v: &Value, level: &str) -> String {
    let mut s = String::new();
    if flag(v, "waits") {
        s.push_str(
            "\nIt waits: call it in a thread (a hook's handler, a command, a timer, `Thread.Create`).\n",
        );
    }
    if kind == "hook" {
        s.push_str(if flag(v, "asks") {
            "\nIt asks: a handler that returns `false` refuses, and one refusal is enough. The answer is what the handler returns before it first waits.\n"
        } else {
            "\nEach handler runs as its own thread, so it may wait. `handler:Remove()` takes it off.\n"
        });
    }
    let reasons = strings(v, "reasons");
    if !reasons.is_empty() {
        s.push_str(&format!(
            "\nWith `false`, the reason is one of: {}.\n",
            reasons
                .iter()
                .map(|r| format!("`{r}`"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    s.push_str(&items("Parameters", &list(v, "params"), level));
    s.push_str(&items("Handler arguments", &list(v, "args"), level));
    let returns: Vec<&Value> = list(v, "returns")
        .into_iter()
        .filter(|r| !text_of(r, "doc").is_empty())
        .collect();
    s.push_str(&items("Returns", &returns, level));
    for e in list(v, "examples") {
        s.push_str(&example(e, level));
    }
    let see = strings(v, "see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s
}

/// The classes a class builds on, nearest first: `Pickup` → `Object`, `Entity`.
fn ancestors(class: &Value) -> Vec<&'static Entry> {
    let mut out = Vec::new();
    let mut next = class
        .get("extends")
        .and_then(Value::as_str)
        .map(str::to_owned);
    while let Some(name) = next {
        let Some(parent) = DOCS.class(&name) else {
            break;
        };
        if out.iter().any(|e: &&Entry| e.name == parent.name) {
            break;
        }
        next = parent
            .value
            .get("extends")
            .and_then(Value::as_str)
            .map(str::to_owned);
        out.push(parent);
    }
    out
}

const OPERATORS: [(&str, &str); 13] = [
    ("add", "+"),
    ("sub", "-"),
    ("mul", "*"),
    ("div", "/"),
    ("mod", "%"),
    ("pow", "^"),
    ("idiv", "//"),
    ("unm", "-"),
    ("eq", "=="),
    ("lt", "<"),
    ("le", "<="),
    ("len", "#"),
    ("concat", ".."),
];

/// A class or a group with every member: signatures, descriptions and examples.
fn class_summary(e: &Entry) -> String {
    let v = &e.value;
    let name = &e.name;
    let kind = text_of(v, "kind");
    let object = receiver(name);
    let mut s = format!(
        "# {name} ({})\n\n{}\n\n",
        match kind.as_str() {
            "group" => "group",
            "value" => "value type",
            _ => "class",
        },
        e.summary
    );
    s.push_str(&match kind.as_str() {
        "group" => format!(
            "A group: functions with no object, called with a dot (`{name}.Function(...)`)."
        ),
        "value" => format!(
            "A value type: made by calling it (`{name}(...)`), its methods called with a colon on a value (`{object}:Method(...)`)."
        ),
        _ => format!(
            "A class: its functions are called with a dot (`{name}.Function(...)`), its methods with a colon on an object (`{object}:Method(...)`), its properties read without a call (`{object}.Property`) and never change."
        ),
    });
    if v.get("global").and_then(Value::as_bool) == Some(false) {
        s.push_str(&format!(
            " There is no global `{name}`: a script never makes one itself, it gets one from the API."
        ));
    }
    if let Some(sides) = sides_text(v) {
        s.push(' ');
        s.push_str(&sides);
    }
    s.push('\n');
    let parents = ancestors(v);
    if let Some(parent) = parents.first() {
        s.push_str(&format!(
            "\nIt builds on `{}`: a {name} has every property and method of {}, listed at the end.\n",
            parent.name,
            parents
                .iter()
                .map(|p| format!("`{}`", p.name))
                .collect::<Vec<_>>()
                .join(" and ")
        ));
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    if let Some(call) = v.get("call").filter(|c| c.is_object()) {
        s.push_str(&format!(
            "\n## Calling it\n\n```lua\n{name}({}){}\n```\n\n{}\n",
            params_text(call, "params"),
            returns_text(call),
            text_of(call, "summary")
        ));
        s.push_str(&member_body("function", call, "###"));
    }
    let operators = list(v, "operators");
    if !operators.is_empty() {
        s.push_str("\n## Operators\n\n");
        for op in operators {
            let o = text_of(op, "op");
            let symbol = OPERATORS
                .iter()
                .find(|(k, _)| *k == o)
                .map_or(o.as_str(), |(_, sym)| sym);
            let with = text_of(op, "with");
            let returns = text_of(op, "returns");
            if o == "unm" || o == "len" || with.is_empty() {
                s.push_str(&format!("- `{symbol}{name}` gives {returns}\n"));
            } else {
                s.push_str(&format!("- `{name} {symbol} {with}` gives {returns}\n"));
            }
        }
    }
    for (key, title, kind_of) in [
        ("properties", "Properties", "property"),
        ("functions", "Functions", "function"),
        ("methods", "Methods", "method"),
        ("hooks", "Hooks", "hook"),
    ] {
        let members = list(v, key);
        if members.is_empty() {
            continue;
        }
        s.push_str(&format!("\n## {title}\n"));
        for m in members {
            let id = text_of(m, "id");
            s.push_str(&format!(
                "\n### {}\n\n`{id}`{}\n\n```lua\n{}\n```\n\n{}\n",
                id.split_once('/').map_or(id.as_str(), |(_, n)| n),
                if id.ends_with("@ingame") {
                    ", inside an in-game function"
                } else {
                    ""
                },
                member_signature(kind_of, name, &kind, m),
                text_of(m, "summary")
            ));
            s.push_str(&member_body(kind_of, m, "####"));
        }
    }
    for parent in &parents {
        let pv = &parent.value;
        let pk = text_of(pv, "kind");
        let mut lines = String::new();
        for (key, kind_of) in [("properties", "property"), ("methods", "method")] {
            for m in list(pv, key) {
                lines.push_str(&format!(
                    "- `{}`: {} (`{}`)\n",
                    member_signature(kind_of, name, &pk, m),
                    text_of(m, "summary"),
                    text_of(m, "id")
                ));
            }
        }
        if !lines.is_empty() {
            s.push_str(&format!(
                "\n## From {}\n\nOn a {name} as on any {}; each one's id gives its details and example.\n\n{lines}",
                parent.name, parent.name
            ));
        }
    }
    for x in list(v, "examples") {
        s.push_str(&example(x, "##"));
    }
    let see = strings(v, "see");
    if !see.is_empty() {
        s.push_str(&format!("\nSee also: {}\n", see.join(", ")));
    }
    s.push_str(&format!("\nPage: {}\n", ref_url(&e.id)));
    s
}

/// A function, method, property or hook with its examples.
fn member_summary(e: &Entry) -> String {
    let class = e.class.as_deref().unwrap_or_default();
    let mut s = format!(
        "# {} ({} of {class})\n\n```lua\n{}\n```\n\n{}\n",
        e.name,
        e.kind,
        entry_signature(e).unwrap_or_default(),
        e.summary
    );
    if e.id.ends_with("@ingame") {
        s.push_str("\nThis is the one inside an in-game function, in the player's game.\n");
    } else if let Some(sides) = sides_text(&e.value) {
        s.push_str(&format!("\n{sides}\n"));
    }
    s.push_str(&member_body(&e.kind, &e.value, "##"));
    s.push_str(&format!(
        "\nThe whole class, with every member: `ref:class/{class}`.\nPage: {}\n",
        ref_url(&e.id)
    ));
    s
}

/// A reference entry, readable: what the website's page says, in Markdown.
pub fn entry_summary(e: &Entry) -> String {
    match e.kind.as_str() {
        "class" => return class_summary(e),
        "function" | "method" | "property" | "hook" if e.class.is_some() => {
            return member_summary(e);
        }
        _ => {}
    }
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
    if let Some(sides) = sides_text(v) {
        s.push_str(&format!("\n{sides}\n"));
    }
    let contexts = strings(v, "contexts");
    if !contexts.is_empty() {
        s.push_str(&format!("\nUsed in: {}.\n", contexts.join(", ")));
    }
    for key in [
        "usage", "takes", "type", "default", "source", "ace", "console", "audience",
    ] {
        if let Some(x) = v.get(key).and_then(Value::as_str)
            && !x.is_empty()
        {
            s.push_str(&format!("{}: `{x}`\n", key[..1].to_uppercase() + &key[1..]));
        }
    }
    let aliases = strings(v, "aliases");
    if !aliases.is_empty() {
        s.push_str(&format!("Also written: {}\n", aliases.join(", ")));
    }
    if let Some(live) = v.get("live").and_then(Value::as_bool) {
        s.push_str(if live {
            "Takes effect at once, while the server runs.\n"
        } else {
            "Takes effect on the next start.\n"
        });
    }
    let description = text_of(v, "description");
    if !description.is_empty() {
        s.push_str(&format!("\n{}\n", description.trim_end()));
    }
    s.push_str(&items("Parameters", &list(v, "params"), "##"));
    s.push_str(&items("Handler arguments", &list(v, "args"), "##"));
    s.push_str(&items("Fields", &list(v, "fields"), "##"));
    s.push_str(&items("Options", &list(v, "options"), "##"));
    s.push_str(&items("Returns", &list(v, "returns"), "##"));
    for x in list(v, "examples") {
        s.push_str(&example(x, "##"));
    }
    if let Some(example) = v.get("example").and_then(Value::as_str) {
        s.push_str(&format!("\nExample: `{example}`\n"));
    }
    let see = strings(v, "see");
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
            ref_url("ref:class/Player"),
            "https://portal.romevi.net/docs/reference/class/Player"
        );
        // A member is on its class's page, under the anchor the website gives it.
        for (id, anchor) in [
            ("ref:method/Player:SetHealth", "method-SetHealth"),
            ("ref:function/Player.Get", "function-Get"),
            ("ref:property/Player.Name", "property-Name"),
            ("ref:hook/Player.OnDied", "hook-OnDied"),
        ] {
            assert_eq!(
                ref_url(id),
                format!("https://portal.romevi.net/docs/reference/class/Player#{anchor}")
            );
        }
        assert_eq!(
            ref_url("ref:function/Nui.Send@ingame"),
            "https://portal.romevi.net/docs/reference/class/Nui#function-Send-ingame"
        );
        assert_eq!(
            ref_url("ref:page/call"),
            "https://portal.romevi.net/docs/reference/class/Nui#page-call"
        );
        assert_eq!(
            ref_url("ref:native/GET_ENTITY_HEALTH"),
            "https://portal.romevi.net/docs/natives/GET_ENTITY_HEALTH"
        );
        assert_eq!(
            native_name("player.Native.Await.Entity.GET_ENTITY_HEALTH(player)"),
            "GET_ENTITY_HEALTH"
        );
        assert_eq!(
            native_name("Native.Entity.GET_ENTITY_HEALTH"),
            "GET_ENTITY_HEALTH"
        );
        assert_eq!(native_name("entity health"), "entity health");
        assert_eq!(
            plain("See [`Player.Get`](ref:function/Player.Get) **now**.\n```lua\nx()\n```"),
            "See Player.Get now."
        );
    }

    #[test]
    fn guide_links_become_portal_addresses() {
        assert_eq!(
            absolute_links(
                "[The manifest](manifest.md), [install](../owners/install.md#ports), \
[home](../index.md), [here](#below), [Player](ref:class/Player), [web](https://example.com/a.md)",
                "developers"
            ),
            "[The manifest](https://portal.romevi.net/docs/developers/manifest), \
[install](https://portal.romevi.net/docs/owners/install#ports), \
[home](https://portal.romevi.net/docs), [here](#below), [Player](ref:class/Player), \
[web](https://example.com/a.md)"
        );
        assert_eq!(
            absolute_links("[owners](owners/index.md)", ""),
            "[owners](https://portal.romevi.net/docs/owners)"
        );
    }

    #[test]
    fn signatures_read_as_lua() {
        let p = json!({ "name": "SetHealth", "params": [{ "name": "health", "type": "number" }],
            "returns": [{ "type": "boolean" }, { "type": "reason?" }] });
        assert_eq!(
            member_signature("method", "Player", "class", &p),
            "player:SetHealth(health: number): boolean, reason?"
        );
        let f = json!({ "name": "Wait", "params": [{ "name": "ms", "type": "integer", "optional": true }] });
        assert_eq!(
            member_signature("function", "Thread", "group", &f),
            "Thread.Wait(ms?: integer)"
        );
        let r = json!({ "name": "Name", "type": "string" });
        assert_eq!(
            member_signature("property", "Resource", "group", &r),
            "Resource.Name: string"
        );
        assert_eq!(
            member_signature("property", "RelationshipGroup", "class", &r),
            "relationshipGroup.Name: string"
        );
        let h = json!({ "name": "OnCallback", "params": [{ "name": "name", "type": "string" }],
            "args": [{ "name": "player", "type": "Player" }, { "name": "data", "type": "any" }] });
        assert_eq!(
            member_signature("hook", "Nui", "group", &h),
            "Nui.OnCallback(name: string, function(player: Player, data: any) end): Handler"
        );
        let v = json!({ "name": "Print", "params": [{ "name": "values", "type": "any", "variadic": true }] });
        assert_eq!(
            member_signature("function", "Log", "group", &v),
            "Log.Print(...: any)"
        );
    }

    #[test]
    fn repository_paths_are_dropped() {
        let v = json!({ "id": "ref:class/X", "defined_in": "crates/x.api.toml",
            "methods": [{ "id": "ref:method/X:Y", "defined_in": "crates/x.api.toml" }],
            "docs_page": "docs/natives/X.md" });
        assert_eq!(
            public(&v),
            json!({ "id": "ref:class/X", "methods": [{ "id": "ref:method/X:Y" }] })
        );
    }
}
