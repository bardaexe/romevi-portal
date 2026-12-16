// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Input rules, shared by every route that takes the same kind of value. Each returns the value
//! normalised (trimmed, lowercased where case does not matter) or a 400 naming the field.

use crate::platform::error::{ApiError, ApiResult};

pub fn username(value: &str) -> ApiResult<String> {
    let v = value.trim().to_lowercase();
    let ok = (3..=20).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_');
    if ok {
        Ok(v)
    } else {
        Err(ApiError::bad(
            "invalid_username",
            "a username is 3 to 20 letters, digits or underscores",
        ))
    }
}

pub fn email(value: &str) -> ApiResult<String> {
    let v = value.trim().to_lowercase();
    let bad = || ApiError::bad("invalid_email", "that is not an email address");
    if v.len() > 254
        || v.chars()
            .any(|c| c.is_whitespace() || c.is_control() || "<>(),;:\\\"[]".contains(c))
    {
        return Err(bad());
    }
    let (local, domain) = v.rsplit_once('@').ok_or_else(bad)?;
    let domain_ok = domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains("..")
        && domain
            .split('.')
            .all(|label| !label.is_empty() && !label.starts_with('-') && !label.ends_with('-'));
    if local.is_empty() || local.len() > 64 || local.contains('@') || !domain_ok {
        return Err(bad());
    }
    Ok(v)
}

pub fn nickname(value: &str) -> ApiResult<String> {
    let v: String = value.split_whitespace().collect::<Vec<_>>().join(" ");
    let count = v.chars().count();
    if (1..=32).contains(&count) && !v.chars().any(|c| c.is_control() || is_deceptive(c)) {
        Ok(v)
    } else {
        Err(ApiError::bad(
            "invalid_nickname",
            "a nickname is 1 to 32 characters",
        ))
    }
}

/// NIST 800-63B: length matters, composition rules do not. The password is not trimmed.
pub fn password(value: &str, username: &str) -> ApiResult<()> {
    let count = value.chars().count();
    if !(10..=128).contains(&count) {
        return Err(ApiError::bad(
            "weak_password",
            "a password is 10 to 128 characters",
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
        .all(|c| c == value.chars().next().unwrap_or(' '))
    {
        return Err(ApiError::bad(
            "weak_password",
            "pick a less predictable password",
        ));
    }
    Ok(())
}

pub fn text(value: &str, field: &'static str, min: usize, max: usize) -> ApiResult<String> {
    let v = value.trim().to_owned();
    let count = v.chars().count();
    if count < min || count > max || v.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err(ApiError::bad(
            field,
            format!(
                "{} must be {min} to {max} characters",
                field.trim_start_matches("invalid_")
            ),
        ));
    }
    Ok(v)
}

pub fn tags(values: &[String]) -> ApiResult<Vec<String>> {
    if values.len() > 8 {
        return Err(ApiError::bad("invalid_tags", "at most 8 tags"));
    }
    let mut out = Vec::new();
    for value in values {
        let v = value.trim().to_lowercase();
        if !(1..=24).contains(&v.len())
            || !v
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(ApiError::bad(
                "invalid_tags",
                "a tag is 1 to 24 letters, digits or dashes",
            ));
        }
        if !out.contains(&v) {
            out.push(v);
        }
    }
    Ok(out)
}

/// Characters that change how the text around them reads (direction overrides, invisible
/// joiners and marks): `abc\u{202e}gpj.exe` shows as `abcexe.jpg`. Refused in anything shown to
/// other people.
pub fn is_deceptive(c: char) -> bool {
    matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' | '\u{061c}')
}

/// Text other people see (server pages, names): as [`text`], and none of [`is_deceptive`].
pub fn shown(value: &str, field: &'static str, min: usize, max: usize) -> ApiResult<String> {
    let v = text(value, field, min, max)?;
    if v.chars().any(is_deceptive) {
        return Err(ApiError::bad(
            field,
            format!(
                "{} has an invisible or direction-changing character",
                field.trim_start_matches("invalid_")
            ),
        ));
    }
    Ok(v)
}

pub fn slug(value: &str, field: &'static str) -> ApiResult<String> {
    let v = value.trim().to_lowercase();
    if (1..=48).contains(&v.len())
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
    {
        Ok(v)
    } else {
        Err(ApiError::bad(
            field,
            "use 1 to 48 lowercase letters, digits, dashes or underscores",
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
