// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! An uploaded resource's manifest: `manifest.toml`, or `manifest.lua` as servers up to build 14
//! read it. Its keys are the server's to judge; here `manifest.toml` must only be TOML a server
//! can read at all.

use super::package::PackageError;

/// The manifest's file name.
pub const MANIFEST: &str = "manifest.toml";
/// The manifest of servers up to build 14, not looked into here. To delete, with the note in
/// the website's `version-row.tsx`, once no such server is left.
pub const OLD_MANIFEST: &str = "manifest.lua";
/// The largest `manifest.toml`: a server reads no file of a resource's scripts and data past
/// this (`MAX_FILE` in romevi-server's `resource.rs`).
const MAX_BYTES: usize = 1024 * 1024;
/// The byte order mark a UTF-8 file may begin with; servers skip it.
const UTF8_BOM: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Whether `path` is a manifest directly under `prefix` ("" is the top).
pub fn is_under(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|name| name == MANIFEST || name == OLD_MANIFEST)
}

/// Checks the bytes of a `manifest.toml`: within [`MAX_BYTES`], UTF-8 and TOML. The parser is
/// the server's; it bounds how deep tables and lists nest.
pub fn check(bytes: &[u8]) -> Result<(), PackageError> {
    if bytes.len() > MAX_BYTES {
        return Err(PackageError::TooLarge(MANIFEST.to_owned()));
    }
    let bytes = bytes.strip_prefix(UTF8_BOM).unwrap_or(bytes);
    let text =
        std::str::from_utf8(bytes).map_err(|_| PackageError::NotText(MANIFEST.to_owned()))?;
    match toml::de::DeTable::parse(text) {
        Ok(_) => Ok(()),
        Err(error) => {
            let start = error.span().map_or(0, |span| span.start.min(bytes.len()));
            let line = bytes[..start].iter().filter(|&&byte| byte == b'\n').count() + 1;
            Err(PackageError::NotToml(line, error.message().to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_is_accepted_whatever_its_keys_are() {
        let marked = [UTF8_BOM, b"scripts = [\"server.lua\"]\r\n"].concat();
        for bytes in [&b""[..], b"a_later_key = true\n", &marked] {
            assert!(check(bytes).is_ok());
        }
    }

    #[test]
    fn what_is_not_toml_is_refused_with_its_line() {
        let error = check(b"version = \"1\"\nscripts { 'server.lua' }\n").unwrap_err();
        let message = error.to_string();
        assert!(
            message.starts_with("manifest.toml:2: this is not valid TOML: "),
            "{message}"
        );
        let twice = check(b"version = \"1\"\nversion = \"2\"\n").unwrap_err();
        assert!(matches!(twice, PackageError::NotToml(2, _)), "{twice}");
        let unclosed = check(b"version = \"1").unwrap_err();
        assert!(matches!(unclosed, PackageError::NotToml(1, _)));
        assert!(matches!(
            check(&[0xff, 0xfe, 0x00]),
            Err(PackageError::NotText(_))
        ));
    }

    /// On a thread's stack of the size the uploads are checked on (Tokio's default).
    #[test]
    fn hostile_manifests_are_refused_or_read_without_harm() {
        const STACK: usize = 2 * 1024 * 1024;
        /// Room for what stands around the repeated part.
        const AROUND: usize = 16;
        let filled = |part: &str| part.repeat((MAX_BYTES - AROUND) / part.len());
        let hostile = [
            format!("a = {}", filled("[")),
            format!("a = {}", filled("{a=")),
            format!("{}a = 1", filled("a.")),
            format!("[{}a]", filled("a.")),
            format!("a = {{{}a = 1}}", filled("a.")),
            filled("[[a]]\n"),
            filled("a\n"),
            filled("]\n"),
        ];
        let checked = std::thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || {
                for text in &hostile {
                    assert!(text.len() <= MAX_BYTES);
                    let _ = check(text.as_bytes());
                }
                assert!(check(hostile[0].as_bytes()).is_err());
            });
        checked.unwrap().join().unwrap();
        let large = " ".repeat(MAX_BYTES + 1);
        assert!(matches!(
            check(large.as_bytes()),
            Err(PackageError::TooLarge(_))
        ));
    }
}
