// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The two switches for what the anti-cheat may read about a PC. Both are off until an admin
//! switches one on, and that is only possible while the live privacy page names it: the website
//! says so in `/privacy.json`, a file that is published with the page. Each use is recorded, here
//! and in the service.

use std::time::Duration;

use axum::Json;
use axum::extract::State;
use reqwest::Method;
use reqwest::header::{CACHE_CONTROL, CONTENT_TYPE};
use serde::Deserialize;
use serde_json::{Value, json};

use super::client::{Headers, configured};
use super::staff::{Needs, staff};
use crate::identity::{Auth, audit};
use crate::platform::error::{ApiError, ApiResult};
use crate::platform::http::ClientIp;
use crate::state::AppState;

const SERVICE_PATH: &str = "/staff/collecting";
/// How long the website may take to answer.
const PAGE_TIMEOUT: Duration = Duration::from_secs(5);
/// The largest `/privacy.json` read, in bytes.
const PAGE_MAX: usize = 64 * 1024;

/// The switches, by the names the privacy page uses for them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Switches {
    pc_check: bool,
    identifiers: bool,
}

impl Switches {
    /// What is on here and was off `before`.
    fn new_since(self, before: Self) -> Vec<&'static str> {
        [
            ("pc_check", self.pc_check && !before.pc_check),
            ("identifiers", self.identifiers && !before.identifiers),
        ]
        .into_iter()
        .filter_map(|(name, new)| new.then_some(name))
        .collect()
    }
}

/// What the service says is on, and under which version of the privacy page.
#[derive(Deserialize)]
struct Now {
    #[serde(flatten)]
    switches: Switches,
    #[serde(default)]
    privacy_text: Option<String>,
}

/// The website's `/privacy.json`: the version of the page that is live, and what it names.
#[derive(Debug, PartialEq, Eq, Deserialize)]
struct PrivacyPage {
    version: u32,
    covers: Vec<String>,
}

impl PrivacyPage {
    /// The website answers unknown paths with its start page, so only JSON is the file.
    fn read(content_type: &str, body: &[u8]) -> Option<Self> {
        if !content_type.starts_with("application/json") || body.len() > PAGE_MAX {
            return None;
        }
        let page: Self = serde_json::from_slice(body).ok()?;
        (page.version > 0).then_some(page)
    }

    async fn live(url: &str) -> Option<Self> {
        let http = reqwest::Client::builder()
            .timeout(PAGE_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .ok()?;
        let request = http.get(url).header(CACHE_CONTROL, "no-cache");
        let response = request.send().await.ok()?;
        if !response.status().is_success() {
            return None;
        }
        let content_type = response.headers().get(CONTENT_TYPE)?.to_str().ok()?;
        let content_type = content_type.to_owned();
        Self::read(&content_type, &response.bytes().await.ok()?)
    }

    fn names_all(&self, switches: &[&str]) -> bool {
        switches
            .iter()
            .all(|switch| self.covers.iter().any(|covered| covered == switch))
    }
}

fn not_named() -> ApiError {
    ApiError::conflict(
        "privacy_page_first",
        "the live privacy page has to tell players about this first",
    )
}

/// `POST /admin/guard/collecting`: sets both switches. Switching off needs nothing.
pub async fn set(
    State(state): State<AppState>,
    ip: ClientIp,
    Auth(user): Auth,
    Json(wanted): Json<Switches>,
) -> ApiResult<Json<Value>> {
    let headers: Headers = staff(&state, &user, Needs::Admin).await?;
    let guard = configured(&state)?;
    let now = guard
        .send(Method::GET, SERVICE_PATH, headers.clone(), None)
        .await?;
    let now: Now = serde_json::from_value(now).map_err(|_| super::client::unavailable())?;
    let new = wanted.new_since(now.switches);
    let privacy_text = if wanted == Switches::default() {
        None
    } else if new.is_empty() {
        now.privacy_text
    } else {
        let page = PrivacyPage::live(&state.config.privacy_file).await;
        let page = page.filter(|page| page.names_all(&new));
        Some(page.ok_or_else(not_named)?.version.to_string())
    };
    let body = json!({
        "pc_check": wanted.pc_check,
        "identifiers": wanted.identifiers,
        "privacy_text": privacy_text,
    });
    let answer = guard
        .send(Method::POST, SERVICE_PATH, headers, Some(&body))
        .await?;
    audit(&state, Some(user.id), Some(ip), "guard.collecting", body).await;
    Ok(Json(answer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_file_itself_counts() {
        let file = br#"{"version":3,"covers":["pc_check"]}"#;
        let page = PrivacyPage::read("application/json; charset=utf-8", file).unwrap();
        assert!(page.names_all(&["pc_check"]));
        assert!(!page.names_all(&["pc_check", "identifiers"]));
        let json = "application/json";
        assert_eq!(PrivacyPage::read("text/html", file), None);
        assert_eq!(PrivacyPage::read(json, b"<!doctype html>"), None);
        assert_eq!(
            PrivacyPage::read(json, br#"{"version":0,"covers":[]}"#),
            None
        );
        assert_eq!(PrivacyPage::read(json, br#"{"version":3}"#), None);
    }

    #[test]
    fn only_what_goes_on_has_to_be_named() {
        let switches = |pc_check, identifiers| Switches {
            pc_check,
            identifiers,
        };
        let new = |wanted: Switches, before| wanted.new_since(before);
        assert_eq!(
            new(switches(true, true), switches(true, false)),
            ["identifiers"]
        );
        assert!(new(switches(false, true), switches(true, true)).is_empty());
        assert_eq!(
            new(switches(true, false), switches(false, false)),
            ["pc_check"]
        );
    }
}
