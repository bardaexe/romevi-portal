// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How an entry names what it blocks, in lower case and one way however it is written.

use serde::{Deserialize, Serialize};

use crate::platform::error::{ApiError, ApiResult};

/// Hex digits of a SHA-256.
const SHA256_DIGITS: usize = 64;
/// The most characters in an address.
const ADDRESS_MAX: usize = 300;
/// The most characters in a creator's name.
const CREATOR_MAX: usize = 64;
/// The sources a server names (the contract's `source`); `own` is the server itself.
const SOURCES: &[&str] = &["github", "gitlab", "codeberg", "vipermods", "vicemods"];
/// The sites mods have a page on, and the names between slashes that make one mod's: fewest and most.
const PAGES: &[(&str, usize, usize)] = &[
    ("github.com", 2, 2),
    // Its groups may hold groups.
    ("gitlab.com", 2, 8),
    ("codeberg.org", 2, 2),
    // /mods/id
    ("viper-mods.com", 2, 2),
    // /mods/owner/name
    ("vicemods6.com", 3, 3),
];
/// Where a sign-in at Vice Mods may lead: itself, and the service it signs people in with. The
/// launcher carries the same list and checks it again.
const SIGN_IN_HOSTS: &[&str] = &["vicemods6.com", "api.workos.com"];

/// What an entry blocks.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    File,
    Page,
    Creator,
    Source,
}

impl Kind {
    /// Its name in the database.
    pub fn name(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Page => "page",
            Self::Creator => "creator",
            Self::Source => "source",
        }
    }

    /// `text` as this kind of entry holds it, or why it is none.
    pub fn value(self, text: &str) -> ApiResult<String> {
        match self {
            Self::File => sha256(text),
            Self::Page => page(text),
            Self::Creator => creator(text),
            Self::Source => source(text),
        }
    }
}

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

fn is_name(part: &str) -> bool {
    !part.is_empty()
        && part != "."
        && part != ".."
        && part
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
}

/// The address of a mod's page without what follows the mod's own name: a release, a version, `.git`.
pub fn page(text: &str) -> ApiResult<String> {
    let bad = || {
        ApiError::bad(
            "invalid_page",
            "give the address of the mod's page on github.com, gitlab.com, codeberg.org, viper-mods.com or vicemods6.com",
        )
    };
    let cleaned = text.trim().to_ascii_lowercase();
    let address = cleaned.strip_prefix("https://").ok_or_else(bad)?;
    let (host, path) = address.split_once('/').ok_or_else(bad)?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    let (_, fewest, most) = PAGES
        .iter()
        .find(|(site, ..)| *site == host)
        .ok_or_else(bad)?;
    let path = path.split(['?', '#']).next().unwrap_or_default();
    // GitLab puts its own pages behind `/-/`.
    let path = path.split("/-/").next().unwrap_or_default();
    let names: Vec<&str> = path
        .split('/')
        .filter(|name| !name.is_empty())
        .take(*most)
        .collect();
    let joined = names.join("/");
    let joined = joined.strip_suffix(".git").unwrap_or(&joined);
    let page = format!("https://{host}/{joined}");
    if names.len() >= *fewest && joined.split('/').all(is_name) && page.len() <= ADDRESS_MAX {
        Ok(page)
    } else {
        Err(bad())
    }
}

/// `github:name` and the like.
fn creator(text: &str) -> ApiResult<String> {
    let cleaned = text.trim().to_lowercase();
    let known = cleaned.split_once(':').is_some_and(|(source, name)| {
        SOURCES.contains(&source)
            && (1..=CREATOR_MAX).contains(&name.chars().count())
            && name == name.trim()
            && !name.chars().any(char::is_control)
    });
    known.then_some(cleaned).ok_or_else(|| {
        ApiError::bad(
            "invalid_creator",
            format!(
                "name a creator as source:name, the source one of {}",
                SOURCES.join(", ")
            ),
        )
    })
}

fn source(text: &str) -> ApiResult<String> {
    let cleaned = text.trim().to_ascii_lowercase();
    if SOURCES.contains(&cleaned.as_str()) {
        return Ok(cleaned);
    }
    Err(ApiError::bad(
        "invalid_source",
        format!("a source is one of {}", SOURCES.join(", ")),
    ))
}

/// An address a sign-in at Vice Mods may use: `https`, on one of [`SIGN_IN_HOSTS`] or below Vice
/// Mods' own, with nothing but a path.
pub fn sign_in_address(text: &str) -> ApiResult<String> {
    let cleaned = text.trim();
    let allowed = cleaned
        .strip_prefix("https://")
        .and_then(|address| address.split_once('/'))
        .is_some_and(|(host, path)| {
            let known = SIGN_IN_HOSTS.contains(&host) || host.ends_with(".vicemods6.com");
            known
                && host
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-.".contains(&byte))
                && path.split('/').all(is_name)
        });
    if allowed && cleaned.len() <= ADDRESS_MAX {
        return Ok(cleaned.to_owned());
    }
    Err(ApiError::bad(
        "invalid_address",
        format!("an https address on {}", SIGN_IN_HOSTS.join(" or ")),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_named_one_way_however_it_is_written() {
        for written in [
            "https://github.com/Some-One/Benches",
            " https://www.github.com/some-one/benches.git ",
            "https://github.com/some-one/benches/releases/tag/v1.0?x=1#y",
        ] {
            assert_eq!(
                page(written).unwrap(),
                "https://github.com/some-one/benches"
            );
        }
        assert_eq!(
            page("https://gitlab.com/group/part/mod/-/releases").unwrap(),
            "https://gitlab.com/group/part/mod"
        );
        assert_eq!(
            page("https://vicemods6.com/mods/someone/cars/v/1.2.0").unwrap(),
            "https://vicemods6.com/mods/someone/cars"
        );
        assert_eq!(
            page("https://viper-mods.com/mods/Some-Radio/?ref=1").unwrap(),
            "https://viper-mods.com/mods/some-radio"
        );
    }

    #[test]
    fn anything_else_is_no_page() {
        for wrong in [
            "",
            "benches",
            "https://github.com",
            "https://github.com/one",
            "https://viper-mods.com/mods",
            "https://github.com/one/..",
            "https://github.com/one/two three",
            "https://example.com/one/two",
            "https://github.com@example.com/one/two",
            "http://github.com/one/two",
        ] {
            assert!(page(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn files_creators_and_sources_are_checked() {
        assert_eq!(Kind::File.value(&"AB".repeat(32)).unwrap(), "ab".repeat(32));
        assert_eq!(
            Kind::Creator.value(" GitHub:Some-One ").unwrap(),
            "github:some-one"
        );
        assert_eq!(Kind::Source.value("ViceMods").unwrap(), "vicemods");
        assert_eq!(Kind::Source.value("ViperMods").unwrap(), "vipermods");
        for (kind, wrong) in [
            (Kind::File, "ab"),
            (Kind::Creator, "someone"),
            (Kind::Creator, "own:someone"),
            (Kind::Creator, "github:"),
            (Kind::Source, "own"),
        ] {
            assert!(kind.value(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_sign_in_leads_only_to_vice_mods_and_its_service() {
        for right in [
            "https://api.workos.com/user_management/authorize",
            "https://vicemods6.com/oauth/token",
            "https://api.vicemods6.com/v1/oauth/token",
        ] {
            assert!(sign_in_address(right).is_ok(), "{right}");
        }
        for wrong in [
            "http://vicemods6.com/oauth",
            "https://vicemods6.com.example.com/oauth",
            "https://evilvicemods6.com/oauth",
            "https://vicemods6.com@example.com/oauth",
            "https://vicemods6.com:8443/oauth",
            "https://api.workos.com/a?client_id=x",
            "https://other.workos.com/a",
        ] {
            assert!(sign_in_address(wrong).is_err(), "{wrong}");
        }
    }
}
