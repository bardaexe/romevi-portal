// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Invite codes: 12 characters of Crockford base32 (60 random bits), shown as `XXXX-XXXX-XXXX`.
//! What a player types is read leniently: any case, dashes and spaces anywhere, `I` and `L` as
//! `1`, `O` as `0`.

use crate::platform::crypto;

/// Crockford's base32: no I, L, O or U, so a code reads aloud without doubt.
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Characters in a code.
pub const LENGTH: usize = 12;
/// Characters between two dashes when a code is shown.
const GROUP: usize = 4;
/// Bits each character carries.
const BITS_PER_CHARACTER: usize = 5;
/// The most characters read from what a player typed: a code with dashes and some spaces.
const TYPED_MAX: usize = 32;

/// A new code: what the owner hands out (`XXXX-XXXX-XXXX`), and the SHA-256 kept of it.
pub fn new() -> (String, [u8; 32]) {
    let random = u64::from_le_bytes(crypto::random_bytes::<8>());
    let plain: String = (0..LENGTH)
        .map(|index| {
            let slot = (random >> (index * BITS_PER_CHARACTER)) & (ALPHABET.len() as u64 - 1);
            ALPHABET[slot as usize] as char
        })
        .collect();
    let hash = hash(&plain);
    (shown(&plain), hash)
}

/// The SHA-256 kept of a code, from its plain form (12 characters, no dashes).
pub fn hash(plain: &str) -> [u8; 32] {
    crypto::sha256(plain.as_bytes())
}

/// What a player typed, as the plain code (12 characters, no dashes); `None` when it cannot be
/// one.
pub fn read(typed: &str) -> Option<String> {
    if typed.len() > TYPED_MAX {
        return None;
    }
    let plain: String = typed
        .chars()
        .filter(|character| !matches!(character, '-' | ' '))
        .map(|character| match character.to_ascii_uppercase() {
            'I' | 'L' => '1',
            'O' => '0',
            other => other,
        })
        .collect();
    let valid = plain.len() == LENGTH && plain.bytes().all(|byte| ALPHABET.contains(&byte));
    valid.then_some(plain)
}

/// `XXXX-XXXX-XXXX`.
fn shown(plain: &str) -> String {
    plain
        .as_bytes()
        .chunks(GROUP)
        .map(|chunk| std::str::from_utf8(chunk).unwrap_or_default())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_code_reads_back_to_the_hash_kept() {
        let (code, kept) = new();
        assert_eq!(code.len(), LENGTH + 2);
        assert_eq!(code.matches('-').count(), 2);
        let plain = read(&code).unwrap();
        assert_eq!(hash(&plain), kept);
        assert_ne!(new().0, code, "two codes differ");
    }

    #[test]
    fn typing_is_read_leniently_but_not_loosely() {
        assert_eq!(read("k7qm 3xrd-9wtc").as_deref(), Some("K7QM3XRD9WTC"));
        assert_eq!(read("ILOO-0000-0000").as_deref(), Some("110000000000"));
        assert_eq!(read("K7QM-3XRD-9WT"), None, "too short");
        assert_eq!(read("K7QM-3XRD-9WTCA"), None, "too long");
        assert_eq!(read("K7QM-3XRD-9WTU"), None, "U is not in the alphabet");
        assert_eq!(read(&"-".repeat(40)), None);
    }
}
