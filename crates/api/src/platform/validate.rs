// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Input rules, shared by every route that takes the same kind of value. Each returns the value
//! normalised (trimmed, lowercased where case does not matter) or a 400 naming the field.

use crate::platform::error::{ApiError, ApiResult};

/// A username's fewest characters.
pub const USERNAME_MIN: usize = 3;
/// A username's most characters.
pub const USERNAME_MAX: usize = 20;
/// An email address's most characters (RFC 5321: a 256-octet path less its angle brackets).
pub const EMAIL_MAX: usize = 254;
/// The most characters before an email address's `@` (RFC 5321).
const EMAIL_LOCAL_MAX: usize = 64;
/// A nickname's most characters.
const NICKNAME_MAX: usize = 32;
/// A password's fewest characters.
pub const PASSWORD_MIN: usize = 10;
/// A password's most characters.
pub const PASSWORD_MAX: usize = 128;
/// Tags on one thing, at most.
const MAX_TAGS: usize = 8;
/// A tag's most characters.
const TAG_MAX: usize = 24;
/// A slug's most characters.
const SLUG_MAX: usize = 48;

pub fn username(value: &str) -> ApiResult<String> {
    let cleaned = value.trim().to_lowercase();
    let ok = (USERNAME_MIN..=USERNAME_MAX).contains(&cleaned.len())
        && cleaned
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_');
    if ok {
        Ok(cleaned)
    } else {
        Err(ApiError::bad(
            "invalid_username",
            format!(
                "a username is {USERNAME_MIN} to {USERNAME_MAX} letters, digits or underscores"
            ),
        ))
    }
}

pub fn email(value: &str) -> ApiResult<String> {
    let cleaned = value.trim().to_lowercase();
    let bad = || ApiError::bad("invalid_email", "that is not an email address");
    if cleaned.len() > EMAIL_MAX
        || cleaned.chars().any(|character| {
            character.is_whitespace()
                || character.is_control()
                || "<>(),;:\\\"[]".contains(character)
        })
    {
        return Err(bad());
    }
    let (local, domain) = cleaned.rsplit_once('@').ok_or_else(bad)?;
    let domain_ok = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
        && domain
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'));
    if local.is_empty() || local.len() > EMAIL_LOCAL_MAX || local.contains('@') || !domain_ok {
        return Err(bad());
    }
    Ok(cleaned)
}

pub fn nickname(value: &str) -> ApiResult<String> {
    let cleaned: String = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = cleaned.chars().count();
    if (1..=NICKNAME_MAX).contains(&count)
        && !cleaned
            .chars()
            .any(|character| character.is_control() || is_deceptive(character))
    {
        Ok(cleaned)
    } else {
        Err(ApiError::bad(
            "invalid_nickname",
            format!("a nickname is 1 to {NICKNAME_MAX} characters"),
        ))
    }
}

/// NIST 800-63B: length matters, composition rules do not. The password is not trimmed.
pub fn password(value: &str, username: &str) -> ApiResult<()> {
    let count = value.chars().count();
    if !(PASSWORD_MIN..=PASSWORD_MAX).contains(&count) {
        return Err(ApiError::bad(
            "weak_password",
            format!("a password is {PASSWORD_MIN} to {PASSWORD_MAX} characters"),
        ));
    }
    let lower = value.to_lowercase();
    if !username.is_empty() && lower.contains(&username.to_lowercase()) {
        return Err(ApiError::bad(
            "weak_password",
            "the password cannot contain your username",
        ));
    }
    if value
        .chars()
        .all(|character| character == value.chars().next().unwrap_or(' '))
    {
        return Err(ApiError::bad(
            "weak_password",
            "pick a less predictable password",
        ));
    }
    Ok(())
}

/// `text` as an ILIKE pattern that matches it anywhere, its wildcards taken literally.
pub fn like(text: Option<&str>) -> Option<String> {
    let text = text.map(str::trim).filter(|text| !text.is_empty())?;
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    Some(format!("%{escaped}%"))
}

pub fn text(value: &str, field: &'static str, min: usize, max: usize) -> ApiResult<String> {
    let cleaned = value.trim().to_owned();
    let count = cleaned.chars().count();
    if count < min
        || count > max
        || cleaned
            .chars()
            .any(|character| character.is_control() && character != '\n' && character != '\t')
    {
        return Err(ApiError::bad(
            field,
            format!(
                "{} must be {min} to {max} characters",
                field.trim_start_matches("invalid_")
            ),
        ));
    }
    Ok(cleaned)
}

pub fn tags(values: &[String]) -> ApiResult<Vec<String>> {
    if values.len() > MAX_TAGS {
        return Err(ApiError::bad(
            "invalid_tags",
            format!("at most {MAX_TAGS} tags"),
        ));
    }
    let mut result = Vec::new();
    for value in values {
        let cleaned = value.trim().to_lowercase();
        if !(1..=TAG_MAX).contains(&cleaned.len())
            || !cleaned
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        {
            return Err(ApiError::bad(
                "invalid_tags",
                format!("a tag is 1 to {TAG_MAX} letters, digits or dashes"),
            ));
        }
        if !result.contains(&cleaned) {
            result.push(cleaned);
        }
    }
    Ok(result)
}

/// Characters that change how the text around them reads (direction overrides, invisible
/// joiners and marks): `abc\u{202e}gpj.exe` shows as `abcexe.jpg`. Refused in anything shown to
/// other people.
pub fn is_deceptive(character: char) -> bool {
    matches!(character, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{061c}')
}

/// Text other people see (server pages, names): as [`text`], and none of [`is_deceptive`].
pub fn shown(value: &str, field: &'static str, min: usize, max: usize) -> ApiResult<String> {
    let cleaned = text(value, field, min, max)?;
    if cleaned.chars().any(is_deceptive) {
        return Err(ApiError::bad(
            field,
            format!(
                "{} has an invisible or direction-changing character",
                field.trim_start_matches("invalid_")
            ),
        ));
    }
    Ok(cleaned)
}

pub fn slug(value: &str, field: &'static str) -> ApiResult<String> {
    let cleaned = value.trim().to_lowercase();
    if (1..=SLUG_MAX).contains(&cleaned.len())
        && cleaned.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_' || byte == b'-'
        })
    {
        Ok(cleaned)
    } else {
        Err(ApiError::bad(
            field,
            format!("use 1 to {SLUG_MAX} lowercase letters, digits, dashes or underscores"),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        assert_eq!(username(" Dorb1201 ").unwrap(), "dorb1201");
        assert!(
            username("ab").is_err()
                && username("has space").is_err()
                && username("é_name").is_err()
        );
        assert_eq!(
            email(" Someone@Example.COM ").unwrap(),
            "someone@example.com"
        );
        for bad in [
            "plain", "a@b", "a@.b.c", "a b@c.d", "a@b..c", "@b.c", "a@-b.c",
        ] {
            assert!(email(bad).is_err(), "{bad}");
        }
        assert_eq!(nickname("  Dor   B ").unwrap(), "Dor B");
        assert!(password("short", "x").is_err());
        assert!(password("dorb1201-is-me", "dorb1201").is_err());
        assert!(password("aaaaaaaaaaaa", "x").is_err());
        assert!(password("correct horse battery", "dorb1201").is_ok());
        assert!(nickname("evil\u{202e}gpj").is_err());
        assert!(shown("abc\u{202e}gpj.exe", "invalid_name", 1, 64).is_err());
        assert_eq!(
            shown(" Leonida RP ", "invalid_name", 1, 64).unwrap(),
            "Leonida RP"
        );
        assert_eq!(
            tags(&["PvP".into(), "pvp".into(), "rp".into()]).unwrap(),
            vec!["pvp", "rp"]
        );
    }
}
