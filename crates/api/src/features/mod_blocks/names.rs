// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How a mod is named in the list: a file's SHA-256, or its source and its name there
//! (`github:owner/repository`), in lower case.

use crate::platform::error::{ApiError, ApiResult};

/// Hex digits of a SHA-256.
const SHA256_DIGITS: usize = 64;
/// The most characters in a mod's key.
const KEY_MAX: usize = 200;

/// A site mods come from: its name in a key, its web address, and the parts a mod's name has there.
struct Site {
    name: &'static str,
    host: Option<&'static str>,
    /// Names between slashes: fewest and most.
    parts: (usize, usize),
}

const SITES: &[Site] = &[
    Site {
        name: "github",
        host: Some("github.com"),
        parts: (2, 2),
    },
    // Its groups may hold groups.
    Site {
        name: "gitlab",
        host: Some("gitlab.com"),
        parts: (2, 8),
    },
    Site {
        name: "codeberg",
        host: Some("codeberg.org"),
        parts: (2, 2),
    },
    Site {
        name: "vicemods",
        host: None,
        parts: (2, 2),
    },
    Site {
        name: "keystone",
        host: None,
        parts: (1, 1),
    },
];

/// A SHA-256 in lower case, or why it is none.
pub fn sha256(text: &str) -> ApiResult<String> {
    let cleaned = text.trim().to_ascii_lowercase();
    if cleaned.len() == SHA256_DIGITS && cleaned.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Ok(cleaned);
    }
    Err(ApiError::bad(
        "invalid_sha256",
        "a SHA-256 is 64 hex digits",
    ))
}

fn is_part(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

/// The repository in a page's path: what follows it (`/releases/...`, GitLab's `/-/...`) and
/// `.git` left out.
fn repository(path: &str, site: &Site) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    let path = path.split("/-/").next().unwrap_or_default();
    let parts: Vec<&str> = path
        .split('/')
        .filter(|part| !part.is_empty())
        .take(site.parts.1)
        .collect();
    parts.join("/")
}

/// `text` (a key, or the address of a repository) as a key; an error when it is neither.
pub fn mod_key(text: &str) -> ApiResult<String> {
    let bad = || {
        ApiError::bad(
            "invalid_mod",
            "name the mod as github:owner/repository, gitlab:, codeberg:, vicemods:owner/name or keystone:id, or give its repository's address",
        )
    };
    let cleaned = text.trim().to_ascii_lowercase();
    let (site, name) = match cleaned.strip_prefix("https://") {
        Some(address) => {
            let (host, path) = address.split_once('/').ok_or_else(bad)?;
            let host = host.strip_prefix("www.").unwrap_or(host);
            let site = SITES
                .iter()
                .find(|site| site.host == Some(host))
                .ok_or_else(bad)?;
            (site, repository(path, site))
        }
        None => {
            let (name, rest) = cleaned.split_once(':').ok_or_else(bad)?;
            let site = SITES
                .iter()
                .find(|site| site.name == name)
                .ok_or_else(bad)?;
            (site, rest.to_owned())
        }
    };
    let name = name.strip_suffix(".git").unwrap_or(&name);
    let count = name.split('/').count();
    let key = format!("{}:{name}", site.name);
    let fits = (site.parts.0..=site.parts.1).contains(&count) && name.split('/').all(is_part);
    if fits && key.len() <= KEY_MAX {
        Ok(key)
    } else {
        Err(bad())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_is_named_one_way_however_it_is_written() {
        for written in [
            "github:Some-One/Benches",
            " https://github.com/some-one/benches ",
            "https://www.github.com/some-one/benches.git",
            "https://github.com/some-one/benches/releases/tag/v1.0?x=1#y",
        ] {
            assert_eq!(mod_key(written).unwrap(), "github:some-one/benches");
        }
        assert_eq!(
            mod_key("https://gitlab.com/group/part/mod/-/releases").unwrap(),
            "gitlab:group/part/mod"
        );
        assert_eq!(mod_key("keystone:car-pack").unwrap(), "keystone:car-pack");
    }

    #[test]
    fn anything_else_is_no_mod() {
        for wrong in [
            "",
            "benches",
            "github:",
            "github:one",
            "github:one/two/three",
            "github:one/..",
            "github:one/two three",
            "https://example.com/one/two",
            "https://github.com/one",
            "http://github.com/one/two",
        ] {
            assert!(mod_key(wrong).is_err(), "{wrong}");
        }
        assert!(mod_key(&format!("github:a/{}", "b".repeat(KEY_MAX))).is_err());
    }

    #[test]
    fn a_sha256_is_64_hex_digits() {
        assert_eq!(sha256(&"AB".repeat(32)).unwrap(), "ab".repeat(32));
        for wrong in ["", "ab", &"zz".repeat(32), &"ab".repeat(33)] {
            assert!(sha256(wrong).is_err());
        }
    }
}
