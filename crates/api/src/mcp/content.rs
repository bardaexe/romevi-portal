// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Where the documentation comes from, and keeping it current.
//!
//! The docs site (`PORTAL_DOCS_URL`, `https://docs.romevi.net`) publishes what the API reads as
//! one file: `/content/version.json` is `{"version": "<16 hex>", "file":
//! "/content/api.<version>.json"}`, and that file holds the guides and the site's own pages as
//! Markdown and the sidebar, the reference, the sync's record and the catalog as the files' text
//! ([`Content`]). The API reads it at the start, then asks for the version every five minutes
//! and fetches the new file when it changes; the parse runs off the async threads and the new
//! docs are swapped in whole ([`super::docs::set`]). A failure leaves the docs in use as they
//! are, and is tried again.
//!
//! With `PORTAL_DOCS_DIR`, a romevi-docs checkout is read from disk once instead: its
//! `content/` and `pages/`, the same files.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, bail};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;
use url::Url;

use super::docs::{self, Docs};
use crate::platform::config::DocsConfig;

/// How often the docs site is asked for its version once the docs are loaded.
const POLL: Duration = Duration::from_secs(5 * 60);
/// How soon to try again while no docs could be loaded yet.
const RETRY: Duration = Duration::from_secs(30);
/// How long the start waits for the first load before it serves without docs.
const FIRST_LOAD: Duration = Duration::from_secs(30);
/// The longest one request to the docs site may take, the content file (tens of MB) included.
const TIMEOUT: Duration = Duration::from_secs(120);

/// The documentation's files as they are: what the docs site's content file holds, and what
/// [`Content::read_dir`] reads from a checkout. Every field may be missing.
#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Content {
    /// The docs site's version of it; None from a folder.
    pub version: Option<String>,
    /// `content/site/**.md`: the path under `site` with `/`, and the Markdown (LF).
    pub guides: Vec<(String, String)>,
    /// `pages/*.md`: the docs site's own pages.
    pub pages: Vec<(String, String)>,
    /// `content/nav.json`.
    pub nav: Option<String>,
    /// `content/romevi-api.json`.
    pub reference: Option<String>,
    /// `content/SOURCE.json`.
    pub source: Option<String>,
    /// `content/catalog/catalog.json`.
    pub catalog: Option<String>,
    /// `content/catalog/objects.txt`.
    pub objects: Option<String>,
    /// `content/catalog/objects-keys.json`.
    pub object_keys: Option<String>,
}

/// Every `.md` file under `base`, by its path under `base` with `/`, in path order, its line
/// ends made LF (as the docs site does).
fn markdown(dir: &Path, base: &Path, out: &mut Vec<(String, String)>) -> anyhow::Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| dir.display().to_string()),
    };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            markdown(&path, base, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            let name = path
                .strip_prefix(base)
                .context("a file under its folder")?
                .to_string_lossy()
                .replace('\\', "/");
            let text = std::fs::read_to_string(&path)
                .with_context(|| path.display().to_string())?
                .replace("\r\n", "\n");
            out.push((name, text));
        }
    }
    Ok(())
}

/// A file's text, or None when it is not there.
fn optional(path: &Path) -> anyhow::Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e).with_context(|| path.display().to_string()),
    }
}

impl Content {
    /// Reads a romevi-docs checkout: `content/site/**.md`, `content/nav.json`,
    /// `content/romevi-api.json`, `content/SOURCE.json`, `content/catalog/catalog.json`,
    /// `content/catalog/objects.txt`, `content/catalog/objects-keys.json` and `pages/*.md`.
    pub fn read_dir(dir: &Path) -> anyhow::Result<Content> {
        let content = dir.join("content");
        if !content.is_dir() {
            bail!(
                "{} is not a romevi-docs checkout: no content folder",
                dir.display()
            );
        }
        let site = content.join("site");
        let pages = dir.join("pages");
        let catalog = content.join("catalog");
        let mut out = Content::default();
        markdown(&site, &site, &mut out.guides)?;
        markdown(&pages, &pages, &mut out.pages)?;
        out.nav = optional(&content.join("nav.json"))?;
        out.reference = optional(&content.join("romevi-api.json"))?;
        out.source = optional(&content.join("SOURCE.json"))?;
        out.catalog = optional(&catalog.join("catalog.json"))?;
        out.objects = optional(&catalog.join("objects.txt"))?;
        out.object_keys = optional(&catalog.join("objects-keys.json"))?;
        Ok(out)
    }
}

/// `/content/version.json`.
#[derive(Debug, Deserialize)]
pub struct Version {
    pub version: String,
    /// The content file's path on the site: `/content/api.<version>.json`.
    pub file: String,
}

/// Reads the docs site.
pub struct Site {
    http: reqwest::Client,
    /// The site's address without a trailing slash.
    base: String,
}

impl Site {
    pub fn new(base: &Url) -> anyhow::Result<Self> {
        let http = reqwest::Client::builder()
            .user_agent(concat!("romevi-portal-api/", env!("CARGO_PKG_VERSION")))
            .timeout(TIMEOUT)
            .build()
            .context("an HTTP client")?;
        Ok(Self {
            http,
            base: base.as_str().trim_end_matches('/').to_owned(),
        })
    }

    pub fn base(&self) -> &str {
        &self.base
    }

    async fn get(&self, path: &str) -> anyhow::Result<bytes::Bytes> {
        let url = format!("{}{path}", self.base);
        let response = self
            .http
            .get(&url)
            .header(reqwest::header::CACHE_CONTROL, "no-cache")
            .send()
            .await
            .with_context(|| url.clone())?;
        let status = response.status();
        if !status.is_success() {
            bail!("{url}: {status}");
        }
        response.bytes().await.with_context(|| url.clone())
    }

    /// What `/content/version.json` says now.
    pub async fn version(&self) -> anyhow::Result<Version> {
        let body = self.get("/content/version.json").await?;
        let version: Version =
            serde_json::from_slice(&body).context("content/version.json is not readable")?;
        if !version.file.starts_with("/content/") || version.file.contains("..") {
            bail!(
                "content/version.json names {}, which is not under /content/",
                version.file
            );
        }
        Ok(version)
    }

    /// The docs of the version `version.json` names, parsed off the async threads.
    pub async fn load(&self, version: &Version) -> anyhow::Result<Docs> {
        let body = self.get(&version.file).await?;
        let name = version.version.clone();
        tokio::task::spawn_blocking(move || -> anyhow::Result<Docs> {
            let mut content: Content =
                serde_json::from_slice(&body).context("the content file is not readable")?;
            content.version.get_or_insert(name);
            Ok(Docs::from_content(&content))
        })
        .await
        .context("the parse stopped")?
    }

    /// The docs of the site's version when it is not `current`; None when it is.
    pub async fn newer(&self, current: Option<&str>) -> anyhow::Result<Option<(String, Docs)>> {
        let version = self.version().await?;
        if current == Some(version.version.as_str()) {
            return Ok(None);
        }
        let docs = self.load(&version).await?;
        Ok(Some((version.version, docs)))
    }
}

fn loaded(docs: &Docs, from: &str) {
    tracing::info!(
        from,
        version = docs.version.as_deref().unwrap_or("-"),
        commit = docs.commit.as_deref().unwrap_or("-"),
        guides = docs.guides.len(),
        entries = docs.entries.len(),
        natives = docs.natives.len(),
        catalog_kinds = docs.catalog.as_ref().map_or(0, |c| c.kind_names().len()),
        "docs loaded"
    );
}

/// Loads the docs and keeps them current in the background. Waits for the first attempt, at
/// most [`FIRST_LOAD`], so that the first requests have them; never fails: without the docs
/// the API serves anyway (empty answers) and keeps trying.
pub async fn start(config: DocsConfig) {
    let (ready, first) = oneshot::channel();
    tokio::spawn(keep(config, ready));
    if tokio::time::timeout(FIRST_LOAD, first).await.is_err() {
        tracing::warn!("the docs are still loading: serving without them until they arrive");
    }
}

async fn keep(config: DocsConfig, ready: oneshot::Sender<()>) {
    match config {
        DocsConfig::Dir(dir) => {
            let from = dir.display().to_string();
            let parsed = tokio::task::spawn_blocking(move || -> anyhow::Result<Docs> {
                Ok(Docs::from_content(&Content::read_dir(&dir)?))
            })
            .await
            .context("the parse stopped")
            .and_then(|r| r);
            match parsed {
                Ok(new) => {
                    loaded(&new, &from);
                    docs::set(new);
                }
                Err(error) => {
                    tracing::warn!(
                        from,
                        error = format!("{error:#}"),
                        "the docs could not be read"
                    );
                }
            }
            let _ = ready.send(());
        }
        DocsConfig::Url(base) => {
            let site = match Site::new(&base) {
                Ok(site) => site,
                Err(error) => {
                    tracing::warn!(error = format!("{error:#}"), "the docs cannot be fetched");
                    let _ = ready.send(());
                    return;
                }
            };
            let mut ready = Some(ready);
            let mut current: Option<String> = None;
            loop {
                match site.newer(current.as_deref()).await {
                    Ok(Some((version, new))) => {
                        loaded(&new, site.base());
                        docs::set(new);
                        current = Some(version);
                    }
                    Ok(None) => {}
                    Err(error) => tracing::warn!(
                        from = site.base(),
                        error = format!("{error:#}"),
                        "the docs could not be loaded; the ones in use stay"
                    ),
                }
                if let Some(ready) = ready.take() {
                    let _ = ready.send(());
                }
                tokio::time::sleep(if current.is_some() { POLL } else { RETRY }).await;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::routing::get;

    /// The docs site's two files from the checkout, served on a local port, read through
    /// [`Site`] as from the real one.
    #[tokio::test]
    async fn the_site_is_read_and_read_again_only_when_it_changes() {
        let mut content = Content::read_dir(&docs::checkout()).expect("the romevi-docs checkout");
        content.version = Some("0123456789abcdef".to_owned());
        let file = serde_json::to_string(&content).expect("json");
        let index = r#"{"version":"0123456789abcdef","file":"/content/api.0123456789abcdef.json"}"#;
        let app = Router::new()
            .route("/content/version.json", get(move || async move { index }))
            .route(
                "/content/api.0123456789abcdef.json",
                get(move || async move { file }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("a port");
        let address = listener.local_addr().expect("address");
        tokio::spawn(async move { axum::serve(listener, app).await });

        let site = Site::new(&format!("http://{address}/").parse().expect("url")).expect("site");
        let (version, docs) = site
            .newer(None)
            .await
            .expect("loads")
            .expect("a new version");
        assert_eq!(version, "0123456789abcdef");
        assert_eq!(docs.version.as_deref(), Some("0123456789abcdef"));
        assert!(docs.guides.len() > 30, "guides: {}", docs.guides.len());
        assert!(docs.guide("ai").is_some(), "the site's own page");
        assert!(docs.natives.len() > 5000);
        assert!(docs.catalog.is_some());
        assert!(
            site.newer(Some("0123456789abcdef"))
                .await
                .expect("asks")
                .is_none(),
            "the same version is not fetched again"
        );

        // A site that is down is an error, not a panic.
        let down = Site::new(&"http://127.0.0.1:9/".parse().expect("url")).expect("site");
        assert!(down.newer(None).await.is_err());
    }

    #[test]
    fn version_json_must_name_a_content_file() {
        let v: Version =
            serde_json::from_str(r#"{"version":"x","file":"/content/api.x.json"}"#).expect("json");
        assert_eq!(v.file, "/content/api.x.json");
        // Missing fields of the content file are empty, not an error.
        let c: Content =
            serde_json::from_str(r##"{"guides":[["index.md","# Hi\n"]]}"##).expect("json");
        assert_eq!(c.guides.len(), 1);
        assert!(c.catalog.is_none() && c.pages.is_empty());
    }
}
