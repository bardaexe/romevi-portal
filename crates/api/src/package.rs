//! Turns an uploaded resource (a zip) into the package a server runs: checked, Lua obfuscated,
//! repacked, then encrypted with a key of its own.
//!
//! Untrusted input, so: entry count, per-file and total sizes are capped while reading (a
//! declared size is never trusted: zip bombs lie), paths must stay inside the resource (no `..`,
//! no absolute paths, no links), and only the files a resource uses are kept.

use std::io::{Cursor, Read, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use lmp_obfuscator::{obfuscate, Options};

pub const MAX_ENTRIES: usize = 2000;
pub const MAX_FILE_BYTES: u64 = 32 * 1024 * 1024;
pub const MAX_TOTAL_BYTES: u64 = 256 * 1024 * 1024;
const MANIFEST: &str = "fxmanifest.lua";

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
    #[error("the zip needs an fxmanifest.lua at its top (or in a single top folder)")]
    NoManifest,
    #[error("{0} is not UTF-8 text")]
    NotText(String),
    #[error("{0}: {1}")]
    Lua(String, String),
    #[error("the zip could not be read: {0}")]
    Corrupt(String),
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct FileEntry {
    pub path: String,
    pub size: u64,
    pub obfuscated: bool,
}

pub struct Packaged {
    pub zip: Vec<u8>,
    pub files: Vec<FileEntry>,
}

fn junk(path: &str) -> bool {
    path.split('/').any(|part| part == "__MACOSX" || part == ".git" || part == ".DS_Store" || part == "Thumbs.db")
}

pub fn package(upload: &[u8], seed: u64) -> Result<Packaged, PackageError> {
    let mut archive = ZipArchive::new(Cursor::new(upload)).map_err(|_| PackageError::NotZip)?;
    if archive.len() > MAX_ENTRIES {
        return Err(PackageError::TooManyEntries);
    }
    let mut files: Vec<(String, Vec<u8>)> = Vec::new();
    let mut total = 0u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| PackageError::Corrupt(e.to_string()))?;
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
            .map_err(|e| PackageError::Corrupt(e.to_string()))?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(PackageError::TooLarge(path));
        }
        total += bytes.len() as u64;
        if total > MAX_TOTAL_BYTES {
            return Err(PackageError::TotalTooLarge);
        }
        files.push((path, bytes));
    }

    // Zipping a folder puts everything under its name: accept that and strip it.
    if !files.iter().any(|(p, _)| p == MANIFEST) {
        let top = files.first().and_then(|(p, _)| p.split_once('/')).map(|(t, _)| format!("{t}/"));
        match top {
            Some(top)
                if files.iter().all(|(p, _)| p.starts_with(&top))
                    && files.iter().any(|(p, _)| *p == format!("{top}{MANIFEST}")) =>
            {
                for (p, _) in &mut files {
                    *p = p[top.len()..].to_owned();
                }
            }
            _ => return Err(PackageError::NoManifest),
        }
    }

    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut listing = Vec::new();
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (n, (path, bytes)) in files.into_iter().enumerate() {
        let lua = path.to_ascii_lowercase().ends_with(".lua");
        let (bytes, obfuscated) = if lua && path != MANIFEST {
            let source = String::from_utf8(bytes).map_err(|_| PackageError::NotText(path.clone()))?;
            let options = Options { seed: seed ^ (n as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15), ..Options::default() };
            let out = obfuscate(&source, &options).map_err(|e| PackageError::Lua(path.clone(), e.to_string()))?;
            (out.into_bytes(), true)
        } else {
            if path == MANIFEST {
                std::str::from_utf8(&bytes).map_err(|_| PackageError::NotText(path.clone()))?;
            }
            (bytes, false)
        };
        out.start_file(path.as_str(), options).map_err(|e| PackageError::Corrupt(e.to_string()))?;
        out.write_all(&bytes).map_err(|e| PackageError::Corrupt(e.to_string()))?;
        listing.push(FileEntry { path, size: bytes.len() as u64, obfuscated });
    }
    let zip = out.finish().map_err(|e| PackageError::Corrupt(e.to_string()))?.into_inner();
    Ok(Packaged { zip, files: listing })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn zip_of(files: &[(&str, &str)]) -> Vec<u8> {
        let mut w = ZipWriter::new(Cursor::new(Vec::new()));
        for (name, body) in files {
            w.start_file(*name, SimpleFileOptions::default()).unwrap();
            w.write_all(body.as_bytes()).unwrap();
        }
        w.finish().unwrap().into_inner()
    }

    fn read(zip: &[u8], name: &str) -> String {
        let mut a = ZipArchive::new(Cursor::new(zip)).unwrap();
        let mut s = String::new();
        a.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn lua_is_obfuscated_and_the_manifest_kept() {
        let manifest = "fx_version 'cerulean'\ngame 'leonida'\nserver_script 'server.lua'\n";
        let upload = zip_of(&[
            ("myres/fxmanifest.lua", manifest),
            ("myres/server.lua", "local secretName = 'hidden value' print(secretName)"),
            ("myres/ui/index.html", "<p>hi</p>"),
            ("myres/.git/config", "x"),
        ]);
        let p = package(&upload, 1).unwrap();
        let paths: Vec<_> = p.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["fxmanifest.lua", "server.lua", "ui/index.html"]);
        assert_eq!(read(&p.zip, "fxmanifest.lua"), manifest);
        let server = read(&p.zip, "server.lua");
        assert!(!server.contains("secretName") && !server.contains("hidden value"));
        assert_eq!(read(&p.zip, "ui/index.html"), "<p>hi</p>");
    }

    #[test]
    fn bad_uploads_are_refused() {
        assert!(matches!(package(b"not a zip", 1), Err(PackageError::NotZip)));
        assert!(matches!(package(&zip_of(&[("a.lua", "print(1)")]), 1), Err(PackageError::NoManifest)));
        assert!(matches!(
            package(&zip_of(&[("fxmanifest.lua", ""), ("../evil.lua", "x")]), 1),
            Err(PackageError::UnsafePath(_))
        ));
        assert!(matches!(
            package(&zip_of(&[("fxmanifest.lua", ""), ("bad.lua", "local = 1")]), 1),
            Err(PackageError::Lua(..))
        ));
    }
}
