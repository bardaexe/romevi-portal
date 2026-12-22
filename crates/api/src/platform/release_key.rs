// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The key that signs release manifests (`features::releases::manifest`): an Ed25519 key of its
//! own, given in `PORTAL_RELEASE_SIGNING_KEY` and never stored in the database, so neither the
//! join tickets' key nor a copy of the database can sign a release. The launcher carries the
//! public half in its own code. Without the variable nothing is signed.

use std::fmt;

use anyhow::Context;
use ed25519_dalek::SigningKey;
use serde_json::{Value, json};
use zeroize::Zeroizing;

use super::signing::{compact, jwk, kid_of};

/// Bytes of an Ed25519 private key (its seed, RFC 8032).
const SEED_BYTES: usize = 32;

#[derive(Clone)]
pub struct ReleaseKey {
    kid: String,
    key: SigningKey,
}

/// Names the key by its id only: the private half is never written out.
impl fmt::Debug for ReleaseKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "ReleaseKey({})", self.kid)
    }
}

impl ReleaseKey {
    /// The key from its 64 hex digits (`openssl rand -hex 32`). The error never repeats them.
    pub fn from_hex(text: &str) -> anyhow::Result<Self> {
        let mut seed = Zeroizing::new([0u8; SEED_BYTES]);
        hex::decode_to_slice(text.trim(), seed.as_mut_slice())
            .ok()
            .context("the release signing key must be 64 hex digits")?;
        let key = SigningKey::from_bytes(&seed);
        Ok(Self {
            kid: kid_of(&key.verifying_key().to_bytes()),
            key,
        })
    }

    /// A compact JWS over `payload` with header `typ`.
    pub fn sign(&self, typ: &str, payload: &Value) -> String {
        compact(&self.key, &self.kid, typ, payload)
    }

    /// The key set (RFC 7517) manifests are checked with.
    pub fn jwks(&self) -> Value {
        json!({ "keys": [jwk(&self.kid, &self.key.verifying_key().to_bytes())] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_64_hex_digits_and_its_error_does_not_repeat_it() {
        assert!(ReleaseKey::from_hex(&format!(" {}\n", "5a".repeat(SEED_BYTES))).is_ok());
        for wrong in ["", "5a5a", &"zz".repeat(SEED_BYTES)] {
            let error = format!("{:?}", ReleaseKey::from_hex(wrong).unwrap_err());
            assert!(wrong.is_empty() || !error.contains(wrong), "{error}");
        }
    }

    #[test]
    fn the_debug_text_holds_no_private_half() {
        let seed = "5a".repeat(SEED_BYTES);
        let key = ReleaseKey::from_hex(&seed).unwrap();
        assert!(!format!("{key:?}").contains(&seed));
    }
}
