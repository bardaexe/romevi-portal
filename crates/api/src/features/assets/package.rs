// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Turns an uploaded resource (a zip) into the package a server runs: checked and repacked with
//! only the resource's own files, contents unchanged.
//!
//! Untrusted input, so: entry count, per-file and total sizes are capped while reading (a
//! declared size is never trusted: zip bombs lie), paths must stay inside the resource (no `..`,
//! no absolute paths, no links), and only the files a resource uses are kept.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

pub const MAX_ENTRIES: usize = 2000;
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
/// The manifest's names: new resources write the first, existing ones keep the second.
const MANIFESTS: [&str; 2] = ["manifest.pluto", "manifest.lua"];
/// Script extensions: both are read the same way.
const SCRIPT_EXTENSIONS: [&str; 2] = [".pluto", ".lua"];

#[derive(Debug, thiserror::Error)]
pub enum PackageError {
    #[error("the upload is not a zip file")]
    NotZip,
    #[error("the zip has more than {MAX_ENTRIES} entries")]
    TooManyEntries,
    #[error("{0} is too large once unpacked")]
    TooLarge(String),
    #[error("the resource is too large once unpacked")]
    TotalTooLarge,
    #[error("{0} has a path outside the resource")]
    UnsafePath(String),
    #[error("{0} is a link; links are not allowed")]
    Link(String),
    #[error(
        "the zip needs a manifest.pluto (or manifest.lua) at its top (or in a single top folder)"
    )]
    NoManifest,
    #[error("the resource has both manifest.pluto and manifest.lua: delete one")]
    BothManifests,
    #[error("{0} is not UTF-8 text")]
    NotText(String),
    #[error("the zip could not be read: {0}")]
    Corrupt(String),
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
}

pub struct Packaged {
    pub zip: Vec<u8>,
    pub files: Vec<FileEntry>,
}

fn junk(path: &str) -> bool {
    path.split('/').any(|part| {
        part == "__MACOSX" || part == ".git" || part == ".DS_Store" || part == "Thumbs.db"
    })
}

/// Checks an upload and repacks the resource's own files, sorted, at the top of the zip.
pub fn package(upload: &[u8]) -> Result<Packaged, PackageError> {
    let mut files = unpack(upload)?;
    strip_top_folder(&mut files)?;
    repack(files)
}

fn corrupt(error: impl std::fmt::Display) -> PackageError {
    PackageError::Corrupt(error.to_string())
}

/// Every file of the zip but the junk, each and all within the size limits.
fn unpack(upload: &[u8]) -> Result<Vec<(String, Vec<u8>)>, PackageError> {
    let mut archive = ZipArchive::new(Cursor::new(upload)).map_err(|_| PackageError::NotZip)?;
    if archive.len() > MAX_ENTRIES {
        return Err(PackageError::TooManyEntries);
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(corrupt)?;
        let raw_name = entry.name().to_owned();
        if entry.is_dir() {
            continue;
        }
        if entry.is_symlink() {
            return Err(PackageError::Link(raw_name));
        }
        let path = entry
            .enclosed_name()
            .ok_or_else(|| PackageError::UnsafePath(raw_name.clone()))?
            .to_string_lossy()
            .replace('\\', "/");
        if junk(&path) {
            continue;
        }
        let mut bytes = Vec::new();
        (&mut entry)
            .take(MAX_FILE_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(corrupt)?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(PackageError::TooLarge(path));
        }
        total += bytes.len() as u64;
        if total > MAX_TOTAL_BYTES {
            return Err(PackageError::TotalTooLarge);
        }
        files.push((path, bytes));
    }
    Ok(files)
}

/// How many of the manifest names are files directly under `prefix` ("" is the top).
fn manifests_under(files: &[(String, Vec<u8>)], prefix: &str) -> usize {
    MANIFESTS
        .iter()
        .filter(|name| {
            let wanted = format!("{prefix}{name}");
            files.iter().any(|(path, _)| *path == wanted)
        })
        .count()
}

/// Zipping a folder puts everything under its name: accept that and strip it. Without a
/// manifest at the top either way, the upload is refused; with both names, too.
fn strip_top_folder(files: &mut [(String, Vec<u8>)]) -> Result<(), PackageError> {
    match manifests_under(files, "") {
        0 => {}
        1 => return Ok(()),
        _ => return Err(PackageError::BothManifests),
    }
    let top = files
        .first()
        .and_then(|(path, _)| path.split_once('/'))
        .map(|(top, _)| format!("{top}/"));
    match top {
        Some(top) if files.iter().all(|(path, _)| path.starts_with(&top)) => {
            match manifests_under(files, &top) {
                0 => Err(PackageError::NoManifest),
                1 => {
                    for (path, _) in files.iter_mut() {
                        *path = path[top.len()..].to_owned();
                    }
                    Ok(())
                }
                _ => Err(PackageError::BothManifests),
            }
        }
        _ => Err(PackageError::NoManifest),
    }
}

fn is_script(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    SCRIPT_EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(extension))
}

/// The files in path order in a new zip, scripts checked to be text, with their listing.
fn repack(mut files: Vec<(String, Vec<u8>)>) -> Result<Packaged, PackageError> {
    let mut result = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut listing = Vec::new();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, bytes) in files {
        if is_script(&path) {
            std::str::from_utf8(&bytes).map_err(|_| PackageError::NotText(path.clone()))?;
        }
        result.start_file(path.as_str(), options).map_err(corrupt)?;
        result.write_all(&bytes).map_err(corrupt)?;
        listing.push(FileEntry {
            path,
            size: bytes.len() as u64,
        });
    }
    let zip = result.finish().map_err(corrupt)?.into_inner();
    Ok(Packaged {
        zip,
        files: listing,
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in files {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .unwrap();
            writer.write_all(body.as_bytes()).unwrap();
        }
        writer.finish().unwrap().into_inner()
    }

    fn read(zip: &[u8], name: &str) -> String {
        let mut archive = ZipArchive::new(Cursor::new(zip)).unwrap();
        let mut contents = String::new();
        archive
            .by_name(name)
            .unwrap()
            .read_to_string(&mut contents)
            .unwrap();
        contents
    }

    #[test]
    fn files_are_kept_as_uploaded_without_junk() {
        let manifest = "fx_version 'cerulean'\nserver_script 'server.lua'\n";
        let upload = zip_of(&[
            ("myres/manifest.lua", manifest),
            (
                "myres/server.lua",
                "local secretName = 'hidden value' print(secretName)",
            ),
            ("myres/ui/index.html", "<p>hi</p>"),
            ("myres/.git/config", "x"),
        ]);
        let package = package(&upload).unwrap();
        let paths: Vec<_> = package
            .files
            .iter()
            .map(|file| file.path.as_str())
            .collect();
        assert_eq!(paths, ["manifest.lua", "server.lua", "ui/index.html"]);
        assert_eq!(read(&package.zip, "manifest.lua"), manifest);
        assert_eq!(
            read(&package.zip, "server.lua"),
            "local secretName = 'hidden value' print(secretName)"
        );
        assert_eq!(read(&package.zip, "ui/index.html"), "<p>hi</p>");
    }

    #[test]
    fn bad_uploads_are_refused() {
        assert!(matches!(package(b"not a zip"), Err(PackageError::NotZip)));
        assert!(matches!(
            package(&zip_of(&[("a.lua", "print(1)")])),
            Err(PackageError::NoManifest)
        ));
        assert!(matches!(
            package(&zip_of(&[("manifest.lua", ""), ("../evil.lua", "x")])),
            Err(PackageError::UnsafePath(_))
        ));
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("manifest.lua", SimpleFileOptions::default())
            .unwrap();
        writer
            .start_file("bad.lua", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&[0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(
            package(&writer.finish().unwrap().into_inner()),
            Err(PackageError::NotText(_))
        ));
    }

    #[test]
    fn either_manifest_name_is_accepted_at_the_top_or_in_a_folder() {
        for name in ["manifest.pluto", "manifest.lua"] {
            let top = package(&zip_of(&[(name, "scripts { 'a' }"), ("ui/x.html", "x")])).unwrap();
            assert_eq!(top.files[0].path, name);
            let folder = package(&zip_of(&[
                (&format!("res/{name}"), "k"),
                ("res/a.txt", "a"),
            ]))
            .unwrap();
            assert!(folder.files.iter().any(|file| file.path == name));
        }
    }

    #[test]
    fn both_manifest_names_are_refused() {
        let both = zip_of(&[("manifest.pluto", ""), ("manifest.lua", "")]);
        let error = package(&both).err().unwrap();
        assert!(matches!(error, PackageError::BothManifests));
        assert_eq!(
            error.to_string(),
            "the resource has both manifest.pluto and manifest.lua: delete one"
        );
        let in_folder = zip_of(&[("res/manifest.pluto", ""), ("res/manifest.lua", "")]);
        assert!(matches!(
            package(&in_folder),
            Err(PackageError::BothManifests)
        ));
    }

    #[test]
    fn pluto_scripts_are_checked_as_text_like_lua_scripts() {
        let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
        writer
            .start_file("manifest.pluto", SimpleFileOptions::default())
            .unwrap();
        writer
            .start_file("bad.pluto", SimpleFileOptions::default())
            .unwrap();
        writer.write_all(&[0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(
            package(&writer.finish().unwrap().into_inner()),
            Err(PackageError::NotText(path)) if path == "bad.pluto"
        ));
        let good = zip_of(&[("manifest.pluto", ""), ("server.pluto", "class A {}")]);
        assert!(package(&good).is_ok());
    }
}
