// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! A server's public page: what its owner sets in Manage servers (`routes::servers`), and the
//! rules every part of it is held to. Everything here is shown to strangers, so text is
//! plain (no control or direction-changing characters; the website escapes it) and pictures are
//! drawn again at fixed sizes (no SVG, no metadata, nothing of the original file).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::platform::error::{ApiError, ApiResult};
use crate::platform::picture::{Encoding, Shape};
use crate::platform::validate;

/// The pictures of a page, each at one size so a page costs the same to load whatever was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Square: the server's logo, beside the name in the server list and on the page.
    Icon,
    /// 5:1, across the top of the page.
    Banner,
}

impl Kind {
    pub const ALL: [Kind; 2] = [Kind::Icon, Kind::Banner];

    pub fn name(self) -> &'static str {
        match self {
            Kind::Icon => "icon",
            Kind::Banner => "banner",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.name() == name)
    }

    pub fn shape(self) -> Shape {
        match self {
            Kind::Icon => Shape {
                width: 192,
                height: 192,
                encoding: Encoding::Png,
            },
            Kind::Banner => Shape {
                width: 1500,
                height: 300,
                encoding: Encoding::Jpeg(80),
            },
        }
    }

    /// Where the picture is kept.
    pub fn key(self, server: Uuid, tag: &str) -> String {
        format!(
            "servers/{server}/{}/{tag}.{}",
            self.name(),
            self.shape().extension()
        )
    }

    /// Where the website loads it from.
    pub fn url(self, server: Uuid, tag: &str) -> String {
        format!(
            "/api/v1/public/servers/{server}/pictures/{}/{tag}",
            self.name()
        )
    }
}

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
        .map(|d| {
            Ok(Detail {
                label: validate::shown(&d.label, "invalid_detail_label", 1, 32)?,
                value: validate::shown(&d.value, "invalid_detail_value", 1, 200)?,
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
        let d = |label: &str, value: &str| Detail {
            label: label.into(),
            value: value.into(),
        };
        assert_eq!(
            details(&[d(" Discord ", "https://discord.gg/x")]).unwrap(),
            [d("Discord", "https://discord.gg/x")]
        );
        assert!(details(&[d("", "x")]).is_err());
        assert!(details(&[d("a", "")]).is_err());
        assert!(details(&[d("a", "evil \u{202e}txt.exe")]).is_err());
        assert!(details(&vec![d("a", "b"); 13]).is_err());
    }

    #[test]
    fn picture_names() {
        let id = Uuid::nil();
        assert_eq!(
            Kind::Banner.key(id, "0123456789abcdef"),
            "servers/00000000-0000-0000-0000-000000000000/banner/0123456789abcdef.jpg"
        );
        assert_eq!(
            Kind::Icon.url(id, "0123456789abcdef"),
            "/api/v1/public/servers/00000000-0000-0000-0000-000000000000/pictures/icon/0123456789abcdef"
        );
        assert_eq!(Kind::parse("banner"), Some(Kind::Banner));
        assert_eq!(Kind::parse("thumbnail"), None);
    }
}
