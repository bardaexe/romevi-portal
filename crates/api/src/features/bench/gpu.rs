// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A GPU's model as the aggregate files it: "NVIDIA GeForce RTX 4070 SUPER" is "RTX 4070 Super".
//! The launcher applies the same steps (checked against `tests/bench/gpu-normalise.json` on
//! both sides), so it finds its own card's row.
//!
//! 1. Remove the marks (R), (TM), (C) in any case, and the characters ® ™ ©.
//! 2. Cut at the first "/" (renderer strings such as "RTX 3060/PCIe/SSE2").
//! 3. Remove every innermost bracketed group, e.g. "(RADV NAVI22)".
//! 4. Split on whitespace. Drop the makers' and filler words and memory sizes ("12GB").
//! 5. Max-Q, Mobile and Laptop mean Laptop, kept once at the end.
//! 6. Give some words a fixed case (RTX, Ti, Super…).
//! 7. With nothing left, use the text after step 3 instead.

use std::collections::BTreeMap;
use std::sync::OnceLock;

const DROP: [&str; 13] = [
    "nvidia", "geforce", "amd", "ati", "radeon", "intel", "apple", "mesa", "gpu", "graphics",
    "series", "with", "design",
];
const CASE: [&str; 14] = [
    "RTX", "GTX", "GT", "RX", "XT", "XTX", "GRE", "Ti", "Super", "Laptop", "Arc", "Pro", "Max",
    "Ultra",
];

pub fn model(name: &str) -> String {
    static MARKS: OnceLock<regex::Regex> = OnceLock::new();
    static GROUP: OnceLock<regex::Regex> = OnceLock::new();
    let marks =
        MARKS.get_or_init(|| regex::Regex::new(r"(?i)\((r|tm|c)\)").expect("a fixed pattern"));
    let group = GROUP.get_or_init(|| regex::Regex::new(r"\([^()]*\)").expect("a fixed pattern"));
    let mut text = marks.replace_all(name, "").replace(['®', '™', '©'], "");
    if let Some(slash) = text.find('/') {
        text.truncate(slash);
    }
    let text = group.replace_all(&text, " ");
    let cleaned: Vec<&str> = text.split_whitespace().collect();
    let mut laptop = false;
    let mut result: Vec<String> = Vec::new();
    for token in &cleaned {
        let lower = token.to_ascii_lowercase();
        let memory = lower.len() > 2
            && lower.ends_with("gb")
            && lower[..lower.len() - 2]
                .bytes()
                .all(|byte| byte.is_ascii_digit());
        if DROP.contains(&lower.as_str()) || memory {
            continue;
        }
        if matches!(lower.as_str(), "max-q" | "mobile" | "laptop") {
            laptop = true;
            continue;
        }
        let fixed = CASE
            .iter()
            .find(|known| known.to_ascii_lowercase() == lower);
        result.push(fixed.map_or_else(|| (*token).to_owned(), |known| (*known).to_owned()));
    }
    if laptop && !result.is_empty() {
        result.push("Laptop".to_owned());
    }
    if result.is_empty() {
        cleaned.join(" ")
    } else {
        result.join(" ")
    }
}

/// The row a model is filed under when it has its own.
pub fn class(model: &str) -> String {
    format!("{model} class")
}

/// Model → tier, from `gpu-tiers.json`: where a model with too few players is shown.
pub fn tiers() -> &'static BTreeMap<String, String> {
    static TIERS: OnceLock<BTreeMap<String, String>> = OnceLock::new();
    TIERS.get_or_init(|| {
        #[derive(serde::Deserialize)]
        struct File {
            tiers: BTreeMap<String, String>,
        }
        serde_json::from_str::<File>(include_str!("gpu-tiers.json"))
            .map(|family| family.tiers)
            .unwrap_or_default()
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    #[test]
    fn names_normalise_as_the_shared_fixture_says() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/bench/gpu-normalise.json");
        let cases: std::collections::BTreeMap<String, String> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        assert!(cases.len() > 10);
        for (name, class) in cases {
            assert_eq!(super::class(&super::model(&name)), class, "{name}");
        }
    }

    #[test]
    fn the_tiers_load() {
        assert_eq!(
            super::tiers().get("GTX 1650").map(String::as_str),
            Some("GTX 1650 / RX 6400 tier")
        );
    }
}
