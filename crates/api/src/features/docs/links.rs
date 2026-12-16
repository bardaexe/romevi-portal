// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Addresses and names: the docs site's addresses of guides, reference entries and natives, as
//! the website makes them, and the names a query may be written as.

/// The docs site: every address the MCP server gives is on it.
pub const SITE: &str = "https://docs.romevi.net";

/// Where the docs were before they had their own site; their old addresses still find a guide.
pub const OLD_SITE: &str = "https://portal.romevi.net";

/// GitHub's heading ids: lower case, punctuation dropped, spaces to hyphens.
pub fn slugify(text: &str) -> String {
    text.trim()
        .to_lowercase()
        .chars()
        .filter(|character| {
            character.is_alphanumeric()
                || character.is_whitespace()
                || *character == '-'
                || *character == '_'
        })
        .map(|character| {
            if character.is_whitespace() {
                '-'
            } else {
                character
            }
        })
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
/// are relative to the guide's folder `dir`, as the docs site's addresses. Other links stay.
pub fn absolute_links(body: &str, directory: &str) -> String {
    let mut result = String::with_capacity(body.len());
    let mut rest = body;
    while let Some(start) = rest.find("](") {
        let (before, after) = rest.split_at(start + 2);
        result.push_str(before);
        rest = after;
        let Some(end) = rest.find(')') else {
            break;
        };
        let target = &rest[..end];
        let (file, anchor) = match target.split_once('#') {
            Some((file, anchor)) => (file, Some(anchor)),
            None => (target, None),
        };
        if file.ends_with(".md") && !file.contains(':') && !file.contains(' ') {
            let mut parts: Vec<&str> = directory
                .split('/')
                .filter(|part| !part.is_empty())
                .collect();
            for piece in file.split('/') {
                match piece {
                    "." | "" => {}
                    ".." => {
                        parts.pop();
                    }
                    part => parts.push(part),
                }
            }
            let path = guide_path(&parts.join("/"));
            result.push_str(SITE);
            result.push('/');
            result.push_str(&path);
            if let Some(anchor) = anchor {
                result.push('#');
                result.push_str(anchor);
            }
        } else {
            result.push_str(target);
        }
        rest = &rest[end..];
    }
    result.push_str(rest);
    result
}

pub fn encode_name(name: &str) -> String {
    let mut result = String::new();
    for character in name.chars() {
        if character.is_ascii_alphanumeric() || "-_.~:@!$&'()*+,;=".contains(character) {
            result.push(character);
        } else {
            let mut buffer = [0u8; 4];
            for byte in character.encode_utf8(&mut buffer).bytes() {
                result.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    result
}

/// A reference id → its address on the website, as the website makes it (`refUrl` in
/// romevi-docs' `src/docs/names.ts`): a class's members are on the class's page under an anchor
/// (`ref:method/Player:SetHealth` → `…/class/Player#method-SetHealth`,
/// `ref:function/Nui.Send@ingame` → `…/class/Nui#function-Send-ingame`), the page's object on
/// `Nui`'s page, a native on its own page.
pub fn ref_url(id: &str) -> String {
    let rest = id.strip_prefix("ref:").unwrap_or(id);
    let (kind, name) = rest.split_once('/').unwrap_or((rest, ""));
    match kind {
        "native" => format!("{SITE}/natives/{}", encode_name(name)),
        "page" => format!("{SITE}/reference/class/Nui#page-{name}"),
        "function" | "method" | "property" | "hook" if name.contains(['.', ':']) => {
            let (path, side) = match name.split_once('@') {
                Some((path, side)) => (path, Some(side)),
                None => (name, None),
            };
            let (class, member) = path.split_once(['.', ':']).unwrap_or((path, ""));
            format!(
                "{SITE}/reference/class/{}#{kind}-{member}{}",
                encode_name(class),
                side.map_or(String::new(), |side| format!("-{side}"))
            )
        }
        _ => format!("{SITE}/reference/{kind}/{}", encode_name(name)),
    }
}

/// The native's name in a query that may be written as a call (`Native.Entity.GET_ENTITY_HEALTH`,
/// `player.Native.Await.Entity.GET_ENTITY_HEALTH(player)`): the part after the last dot.
pub fn native_name(query: &str) -> &str {
    let query = query.trim();
    let query = query.split('(').next().unwrap_or(query).trim_end();
    if query.contains("Native.") || query.contains("native.") {
        query.rsplit('.').next().unwrap_or(query)
    } else {
        query
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            "https://docs.romevi.net/reference/event/romevi:playerDied"
        );
        assert_eq!(
            ref_url("ref:class/Player"),
            "https://docs.romevi.net/reference/class/Player"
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
                format!("https://docs.romevi.net/reference/class/Player#{anchor}")
            );
        }
        assert_eq!(
            ref_url("ref:function/Nui.Send@ingame"),
            "https://docs.romevi.net/reference/class/Nui#function-Send-ingame"
        );
        assert_eq!(
            ref_url("ref:page/call"),
            "https://docs.romevi.net/reference/class/Nui#page-call"
        );
        assert_eq!(
            ref_url("ref:native/GET_ENTITY_HEALTH"),
            "https://docs.romevi.net/natives/GET_ENTITY_HEALTH"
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
    }

    #[test]
    fn guide_links_become_docs_site_addresses() {
        assert_eq!(
            absolute_links(
                "[The manifest](manifest.md), [install](../owners/install.md#ports), \
[home](../index.md), [here](#below), [Player](ref:class/Player), [web](https://example.com/a.md)",
                "developers"
            ),
            "[The manifest](https://docs.romevi.net/developers/manifest), \
[install](https://docs.romevi.net/owners/install#ports), \
[home](https://docs.romevi.net/), [here](#below), [Player](ref:class/Player), \
[web](https://example.com/a.md)"
        );
        assert_eq!(
            absolute_links("[owners](owners/index.md)", ""),
            "[owners](https://docs.romevi.net/owners)"
        );
    }
}
