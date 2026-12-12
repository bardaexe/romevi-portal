//! A server's public page: what its dedicated server sends from server.cfg when it starts, and
//! the rules every part of it is held to. Everything here is shown to strangers, so text is
//! plain (no control or direction-changing characters; the website escapes it) and pictures are
//! drawn again at fixed sizes (no SVG, no metadata, nothing of the original file).

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::picture::{Encoding, Shape};
use crate::validate;

/// The pictures of a page, each at one size so a page costs the same to load whatever was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Square: the server's logo, beside the name in the server list and on the page.
    Icon,
    /// 3:1, across the top of the page.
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
            Kind::Icon => Shape { width: 192, height: 192, encoding: Encoding::Png },
            Kind::Banner => Shape { width: 1200, height: 400, encoding: Encoding::Jpeg(80) },
        }
    }

    /// Where the picture is kept.
    pub fn key(self, server: Uuid, tag: &str) -> String {
        format!("servers/{server}/{}/{tag}.{}", self.name(), self.shape().extension())
    }

    /// Where the website loads it from.
    pub fn url(self, server: Uuid, tag: &str) -> String {
        format!("/api/v1/public/servers/{server}/pictures/{}/{tag}", self.name())
    }
}

/// The countries a server can name as its region (`set sv_region`): ISO 3166-1 alpha-2, and XK
/// (Kosovo). The same list as romevi-server's `config/page.rs`; the website shows each with its
/// flag (`country-flag-icons`, which has all of them).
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

/// What the server sends about its page when it starts.
#[derive(Debug, Default, Deserialize)]
pub struct PageReport {
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub region: String,
    #[serde(default)]
    pub details: Vec<Detail>,
    /// The SHA-256 (hex) of each picture file server.cfg names; a kind left out has none.
    #[serde(default)]
    pub pictures: std::collections::BTreeMap<String, String>,
}

/// The page, checked: every field as it will be stored.
#[derive(Debug, PartialEq, Eq)]
pub struct Page {
    pub description: String,
    pub tags: Vec<String>,
    pub region: String,
    pub details: Vec<Detail>,
    pub pictures: Vec<(Kind, String)>,
}

impl PageReport {
    pub fn check(self) -> ApiResult<Page> {
        let description = validate::shown(&self.description, "invalid_description", 0, 500)?;
        let tags = validate::tags(&self.tags)?;
        let region = self.region.trim().to_ascii_uppercase();
        if !region.is_empty() && !COUNTRIES.contains(&region.as_str()) {
            return Err(ApiError::bad("invalid_region", "region is a country's ISO 3166-1 two-letter code, such as US or DE"));
        }
        if self.details.len() > MAX_DETAILS {
            return Err(ApiError::bad("invalid_details", format!("at most {MAX_DETAILS} details")));
        }
        let mut details = Vec::with_capacity(self.details.len());
        for d in &self.details {
            details.push(Detail {
                label: validate::shown(&d.label, "invalid_detail_label", 1, 32)?,
                value: validate::shown(&d.value, "invalid_detail_value", 1, 200)?,
            });
        }
        let mut pictures = Vec::new();
        for (name, hash) in &self.pictures {
            let kind = Kind::parse(name).ok_or_else(|| ApiError::bad("invalid_picture", "pictures are icon and banner"))?;
            let hash = hash.trim().to_ascii_lowercase();
            if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(ApiError::bad("invalid_picture", "a picture is named by the SHA-256 of its file"));
            }
            pictures.push((kind, hash));
        }
        Ok(Page { description, tags, region, details, pictures })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report() -> PageReport {
        PageReport {
            description: "  Free roam with friends.  ".into(),
            tags: vec!["Racing".into(), "freeroam".into()],
            region: " de ".into(),
            details: vec![Detail { label: "Discord".into(), value: "https://discord.gg/x".into() }],
            pictures: [("icon".to_owned(), "AB".repeat(32))].into(),
        }
    }

    #[test]
    fn a_page_is_trimmed_and_normalized() {
        let page = report().check().unwrap();
        assert_eq!(page.description, "Free roam with friends.");
        assert_eq!(page.tags, ["racing", "freeroam"]);
        assert_eq!(page.region, "DE");
        assert_eq!(COUNTRIES.len(), 250);
        assert_eq!(page.pictures, [(Kind::Icon, "ab".repeat(32))]);
    }

    #[test]
    fn bad_pages_are_refused() {
        type Change = Box<dyn Fn(&mut PageReport)>;
        let cases: Vec<Change> = vec![
            Box::new(|r| r.region = "moon".into()),
            Box::new(|r| r.region = "eu-west".into()),
            Box::new(|r| r.region = "EU".into()),
            Box::new(|r| r.pictures = [("thumbnail".to_owned(), "ab".repeat(32))].into()),
            Box::new(|r| r.pictures = [("background".to_owned(), "ab".repeat(32))].into()),
            Box::new(|r| r.description = "x".repeat(501)),
            Box::new(|r| r.description = "evil \u{202e}txt.exe".into()),
            Box::new(|r| r.details = vec![Detail { label: String::new(), value: "x".into() }]),
            Box::new(|r| r.details = vec![Detail { label: "a".into(), value: "b".into() }; 13]),
            Box::new(|r| r.tags = vec!["<script>".into()]),
            Box::new(|r| r.pictures = [("logo".to_owned(), "ab".repeat(32))].into()),
            Box::new(|r| r.pictures = [("icon".to_owned(), "not a hash".to_owned())].into()),
        ];
        for (i, change) in cases.iter().enumerate() {
            let mut r = report();
            change(&mut r);
            assert!(r.check().is_err(), "case {i}");
        }
    }

    #[test]
    fn picture_names() {
        let id = Uuid::nil();
        assert_eq!(Kind::Banner.key(id, "0123456789abcdef"), "servers/00000000-0000-0000-0000-000000000000/banner/0123456789abcdef.jpg");
        assert_eq!(Kind::Icon.url(id, "0123456789abcdef"), "/api/v1/public/servers/00000000-0000-0000-0000-000000000000/pictures/icon/0123456789abcdef");
        assert_eq!(Kind::parse("banner"), Some(Kind::Banner));
        assert_eq!(Kind::parse("thumbnail"), None);
    }
}
