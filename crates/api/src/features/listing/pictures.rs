// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! The pictures of a server's page: where each kind is kept and served from.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::platform::picture::{Encoding, Shape};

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
        Self::ALL.into_iter().find(|kind| kind.name() == name)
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

#[cfg(test)]
mod tests {
    use super::*;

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
