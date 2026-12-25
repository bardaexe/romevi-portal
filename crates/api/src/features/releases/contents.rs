// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The files a release holds, for its manifest. A package (a ZIP) that ships a [`LIST`] at its
//! root, as the game client's does, is read for it: only the ZIP's index and that one entry are
//! fetched from storage, never the whole package. A release that is a single program is its own
//! list. Nothing here can refuse a release: a package without a list, or one that does not read,
//! is registered with no contents.

use std::io::{self, Read, Seek, SeekFrom};
use std::time::Duration;

use anyhow::{Context, bail};
use tokio::runtime::Handle;

use super::model::{NewRelease, ReleaseFile};
use crate::platform::storage::Storage;

/// The package's own list, in `sha256sum`'s form: a hash, two characters, a path.
const LIST: &str = "SHA256SUMS";
/// The largest list read, in bytes.
const LIST_MAX: u64 = 4 * 1024 * 1024;
/// The most files a list may name.
const FILES_MAX: usize = 20_000;
/// The longest path, in bytes.
const PATH_MAX: usize = 512;
/// Characters of a SHA-256 in hex.
const SHA256_HEX_LEN: usize = 64;
/// How much of a package is fetched from storage at a time, in bytes.
const BLOCK: u64 = 1024 * 1024;
/// How long reading a package's list may take before the release is registered without it.
const READ_TIMEOUT: Duration = Duration::from_secs(20);

/// What the release holds, or None when it does not say or could not be read (logged).
pub async fn of_release(storage: &Storage, release: &NewRelease) -> Option<Vec<ReleaseFile>> {
    let name = release.file_name.trim();
    if !name.to_ascii_lowercase().ends_with(".zip") {
        return Some(vec![ReleaseFile {
            path: name.to_owned(),
            sha256: release.sha256.trim().to_ascii_lowercase(),
        }]);
    }
    let read = tokio::time::timeout(READ_TIMEOUT, listed(storage, &release.storage_key)).await;
    let problem = match read {
        Ok(Ok(files)) => return files,
        Ok(Err(error)) => format!("{error:#}"),
        Err(_) => "storage took too long".to_owned(),
    };
    tracing::warn!(
        product = release.product,
        version = release.version,
        problem,
        "the package's file list could not be read; its manifest names the package only"
    );
    None
}

/// One file of the package at `key`, of at most `most` bytes: only its part of the ZIP is fetched.
pub async fn entry(
    storage: &Storage,
    key: &str,
    path: &'static str,
    most: u64,
) -> anyhow::Result<Vec<u8>> {
    let package = Remote::open(storage, key).await?;
    tokio::task::spawn_blocking(move || {
        let mut archive = zip::ZipArchive::new(package).context("not a ZIP")?;
        let mut bytes = Vec::new();
        let entry = archive.by_name(path)?;
        entry.take(most + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > most {
            bail!("{path} is too large");
        }
        Ok(bytes)
    })
    .await?
}

/// The package's list; None when it ships none.
async fn listed(storage: &Storage, key: &str) -> anyhow::Result<Option<Vec<ReleaseFile>>> {
    let package = Remote::open(storage, key).await?;
    let text = tokio::task::spawn_blocking(move || list_text(package)).await??;
    text.map(|text| parse(&text)).transpose()
}

fn list_text(package: impl Read + Seek) -> anyhow::Result<Option<String>> {
    let mut archive = zip::ZipArchive::new(package).context("not a ZIP")?;
    let entry = match archive.by_name(LIST) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut text = String::new();
    entry.take(LIST_MAX + 1).read_to_string(&mut text)?;
    if text.len() as u64 > LIST_MAX {
        bail!("{LIST} is too large");
    }
    Ok(Some(text))
}

/// Reads `sha256sum`'s lines (`<hash>  ./bin/x` or, in binary mode, `<hash> *./bin/x`). One line
/// that does not read, or a path that leaves the package, refuses the whole list.
fn parse(text: &str) -> anyhow::Result<Vec<ReleaseFile>> {
    let mut files = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let (sha256, rest) = line.split_once(' ').context("a line without a path")?;
        let path = rest
            .strip_prefix([' ', '*'])
            .context("a line without a path")?;
        let path = path.strip_prefix("./").unwrap_or(path);
        if sha256.len() != SHA256_HEX_LEN || !sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            bail!("a line without a SHA-256");
        }
        if !inside(path) {
            bail!("a path that leaves the package");
        }
        if files.len() == FILES_MAX {
            bail!("more than {FILES_MAX} files");
        }
        files.push(ReleaseFile {
            path: path.to_owned(),
            sha256: sha256.to_ascii_lowercase(),
        });
    }
    if files.is_empty() {
        bail!("{LIST} is empty");
    }
    Ok(files)
}

/// A relative path with `/` that stays in its folder.
fn inside(path: &str) -> bool {
    path.len() <= PATH_MAX
        && !path.contains(['\\', ':'])
        && !path.chars().any(char::is_control)
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// A file in storage, read a block at a time. Used on a blocking thread only.
struct Remote {
    storage: Storage,
    key: String,
    runtime: Handle,
    size: u64,
    position: u64,
    /// The block fetched last, and where it starts.
    block: Option<(u64, bytes::Bytes)>,
}

impl Remote {
    async fn open(storage: &Storage, key: &str) -> anyhow::Result<Self> {
        Ok(Self {
            size: storage.size(key).await?,
            storage: storage.clone(),
            key: key.to_owned(),
            runtime: Handle::current(),
            position: 0,
            block: None,
        })
    }
}

impl Read for Remote {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if self.position >= self.size || out.is_empty() {
            return Ok(0);
        }
        let start = self.position - self.position % BLOCK;
        let bytes = match &self.block {
            Some((at, bytes)) if *at == start => bytes.clone(),
            _ => {
                let end = (start + BLOCK).min(self.size);
                let bytes = self
                    .runtime
                    .block_on(self.storage.range(&self.key, start..end))
                    .map_err(io::Error::other)?;
                self.block = Some((start, bytes.clone()));
                bytes
            }
        };
        let rest = bytes
            .get((self.position - start) as usize..)
            .unwrap_or_default();
        let count = rest.len().min(out.len());
        out[..count].copy_from_slice(&rest[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for Remote {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let position = match to {
            SeekFrom::Start(position) => Some(position),
            SeekFrom::End(offset) => self.size.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        };
        self.position = position.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_forms_of_sha256sum_read() {
        let hash = "AB".repeat(32);
        let files = parse(&format!("{hash}  ./bin/a b.exe\n{hash} *VERSION.txt\r\n")).unwrap();
        let paths: Vec<&str> = files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(paths, ["bin/a b.exe", "VERSION.txt"]);
        assert_eq!(files[0].sha256, "ab".repeat(32));
    }

    #[test]
    fn a_list_that_does_not_read_is_refused_whole() {
        let hash = "ab".repeat(32);
        for wrong in [
            String::new(),
            "nothex  a".to_owned(),
            hash.clone(),
            format!("{hash}  ../a"),
            format!("{hash}  /a"),
            format!("{hash}  C:/a"),
            format!("{hash}  a\\..\\b"),
            format!("{hash}  ok\n{hash}  a//b"),
        ] {
            assert!(parse(&wrong).is_err(), "{wrong:?}");
        }
    }
}
