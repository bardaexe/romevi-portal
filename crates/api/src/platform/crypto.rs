// Copyright (c) 2026 ROME VI. All rights reserved.
// SPDX-License-Identifier: LicenseRef-ROMEVI-Proprietary

//! Secrets and keys.
//!
//! - Tokens (sessions, license keys, email links, OAuth codes and tokens) are 32 random bytes from the OS,
//!   shown once and stored as their SHA-256. A plain hash is right for these: they are uniformly
//!   random, so nothing can be guessed from the digest, and lookups stay one index probe.
//! - Passwords are argon2id (OWASP's parameters), hashed off the async threads.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use rand::RngCore;
use rand::rngs::OsRng;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Argon2id memory, in KiB: 19 MiB (OWASP's password storage cheat sheet).
const ARGON2_MEMORY_KIB: u32 = 19 * 1024;
/// Argon2id passes over the memory (OWASP).
const ARGON2_ITERATIONS: u32 = 2;
/// Argon2id lanes (OWASP).
const ARGON2_LANES: u32 = 1;

/// A random token with a readable prefix (`romevi_sk_…`, `romevi_lt_…`), and its digest.
pub fn token(prefix: &str) -> (String, [u8; 32]) {
    let mut bytes = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(bytes.as_mut());
    let text = format!("{prefix}{}", URL_SAFE_NO_PAD.encode(bytes.as_ref()));
    let digest = sha256(text.as_bytes());
    (text, digest)
}

pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

pub fn random_bytes<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

fn argon2() -> Argon2<'static> {
    // OWASP: argon2id, 19 MiB, 2 iterations, 1 lane.
    let params = Params::new(ARGON2_MEMORY_KIB, ARGON2_ITERATIONS, ARGON2_LANES, None)
        .expect("valid argon2 parameters");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub async fn hash_password(password: Zeroizing<String>) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        argon2()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|error| anyhow::anyhow!("hashing failed: {error}"))
    })
    .await?
}

/// A hash to verify against when there is no account, so a missing account takes as long as a
/// wrong password and cannot be told apart by timing.
static DUMMY_HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let salt = SaltString::generate(&mut OsRng);
    argon2()
        .hash_password(b"no account has this password", &salt)
        .map(|hash| hash.to_string())
        .expect("dummy hash")
});

pub async fn verify_password(
    password: Zeroizing<String>,
    phc: Option<String>,
) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let (phc, real) = match phc {
            Some(phc) => (phc, true),
            None => (DUMMY_HASH.clone(), false),
        };
        let parsed = PasswordHash::new(&phc)
            .map_err(|error| anyhow::anyhow!("stored hash unreadable: {error}"))?;
        Ok(argon2()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
            && real)
    })
    .await?
}

/// Compares two digests in constant time.
pub fn same(left: &[u8], right: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    left.len() == right.len() && bool::from(left.ct_eq(right))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn passwords_verify() {
        let hash = hash_password(Zeroizing::new("correct horse".into()))
            .await
            .unwrap();
        assert!(
            verify_password(Zeroizing::new("correct horse".into()), Some(hash.clone()))
                .await
                .unwrap()
        );
        assert!(
            !verify_password(Zeroizing::new("wrong".into()), Some(hash))
                .await
                .unwrap()
        );
        assert!(
            !verify_password(Zeroizing::new("anything".into()), None)
                .await
                .unwrap()
        );
    }

    #[test]
    fn tokens_are_distinct_and_prefixed() {
        let (first, first_digest) = token("romevi_sk_");
        let (second, _) = token("romevi_sk_");
        assert!(first.starts_with("romevi_sk_") && first != second);
        assert!(same(&first_digest, &sha256(first.as_bytes())));
    }
}
