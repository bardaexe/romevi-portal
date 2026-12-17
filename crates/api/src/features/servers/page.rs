// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A server's public page as its owner sets it (`PATCH /servers/{id}`), and the rules every
//! part of it is held to. Everything here is shown to strangers, so text is plain (no control or
//! direction-changing characters; the website escapes it) and pictures are drawn again at fixed
//! sizes (`listing::Kind`: no SVG, no metadata, nothing of the original file).

use serde::{Deserialize, Serialize};

use crate::platform::error::{ApiError, ApiResult};
use crate::platform::validate;

/// The most characters in a detail's label.
const DETAIL_LABEL_MAX: usize = 32;
/// The most characters in a detail's value.
const DETAIL_VALUE_MAX: usize = 200;

/// The countries a server can name as its region: ISO 3166-1 alpha-2, and XK (Kosovo). The
/// website shows each with its name and flag (`country-flag-icons`, which has all of them).
#[rustfmt::skip]
pub const COUNTRIES: &[&str] = &[
    "AD", "AE", "AF", "AG", "AI", "AL", "AM", "AO", "AQ", "AR", "AS", "AT", "AU", "AW", "AX", "AZ", "BA", "BB", "BD", "BE",
    "BF", "BG", "BH", "BI", "BJ", "BL", "BM", "BN", "BO", "BQ", "BR", "BS", "BT", "BV", "BW", "BY", "BZ", "CA", "CC", "CD",
    "CF", "CG", "CH", "CI", "CK", "CL", "CM", "CN", "CO", "CR", "CU", "CV", "CW", "CX", "CY", "CZ", "DE", "DJ", "DK", "DM",
    "DO", "DZ", "EC", "EE", "EG", "EH", "ER", "ES", "ET", "FI", "FJ", "FK", "FM", "FO", "FR", "GA", "GB", "GD", "GE", "GF",
    "GG", "GH", "GI", "GL", "GM", "GN", "GP", "GQ", "GR", "GS", "GT", "GU", "GW", "GY", "HK", "HM", "HN", "HR", "HT", "HU",
    "ID", "IE", "IL", "IM", "IN", "IO", "IQ", "IR", "IS", "IT", "JE", "JM", "JO", "JP", "KE", "KG", "KH", "KI", "KM", "KN",
    "KP", "KR", "KW", "KY", "KZ", "LA", "LB", "LC", "LI", "LK", "LR", "LS", "LT", "LU", "LV", "LY", "MA", "MC", "MD", "ME",
    "MF", "MG", "MH", "MK", "ML", "MM", "MN", "MO", "MP", "MQ", "MR", "MS", "MT", "MU", "MV", "MW", "MX", "MY", "MZ", "NA",
    "NC", "NE", "NF", "NG", "NI", "NL", "NO", "NP", "NR", "NU", "NZ", "OM", "PA", "PE", "PF", "PG", "PH", "PK", "PL", "PM",
    "PN", "PR", "PS", "PT", "PW", "PY", "QA", "RE", "RO", "RS", "RU", "RW", "SA", "SB", "SC", "SD", "SE", "SG", "SH", "SI",
    "SJ", "SK", "SL", "SM", "SN", "SO", "SR", "SS", "ST", "SV", "SX", "SY", "SZ", "TC", "TD", "TF", "TG", "TH", "TJ", "TK",
    "TL", "TM", "TN", "TO", "TR", "TT", "TV", "TW", "TZ", "UA", "UG", "UM", "US", "UY", "UZ", "VA", "VC", "VE", "VG", "VI",
    "VN", "VU", "WF", "WS", "XK", "YE", "YT", "ZA", "ZM", "ZW",
];

pub const MAX_DETAILS: usize = 12;

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub struct Detail {
    pub label: String,
    pub value: String,
}

/// A country's code as stored: uppercase, or empty for none.
pub fn region(text: &str) -> ApiResult<String> {
    let region = text.trim().to_ascii_uppercase();
    if !region.is_empty() && !COUNTRIES.contains(&region.as_str()) {
        return Err(ApiError::bad(
            "invalid_region",
            "region is a country's ISO 3166-1 two-letter code, such as US or DE",
        ));
    }
    Ok(region)
}

/// Extra details shown as label and value, in the owner's order.
pub fn details(given: &[Detail]) -> ApiResult<Vec<Detail>> {
    if given.len() > MAX_DETAILS {
        return Err(ApiError::bad(
            "invalid_details",
            format!("at most {MAX_DETAILS} details"),
        ));
    }
    given
        .iter()
        .map(|detail| {
            Ok(Detail {
                label: validate::shown(&detail.label, "invalid_detail_label", 1, DETAIL_LABEL_MAX)?,
                value: validate::shown(&detail.value, "invalid_detail_value", 1, DETAIL_VALUE_MAX)?,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_are_countries() {
        assert_eq!(region(" de ").unwrap(), "DE");
        assert_eq!(region("").unwrap(), "");
        assert_eq!(region("xk").unwrap(), "XK");
        assert_eq!(COUNTRIES.len(), 250);
        for bad in ["moon", "eu-west", "EU", "D", "DEU"] {
            assert!(region(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn details_are_checked() {
        let detail = |label: &str, value: &str| Detail {
            label: label.into(),
            value: value.into(),
        };
        assert_eq!(
            details(&[detail(" Discord ", "https://discord.gg/x")]).unwrap(),
            [detail("Discord", "https://discord.gg/x")]
        );
        assert!(details(&[detail("", "x")]).is_err());
        assert!(details(&[detail("a", "")]).is_err());
        assert!(details(&[detail("a", "evil \u{202e}txt.exe")]).is_err());
        assert!(details(&vec![detail("a", "b"); 13]).is_err());
    }
}
