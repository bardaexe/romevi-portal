// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Server join tickets: short-lived statements, signed by the portal, that a player is who they
//! say to one game server.
//!
//! A ticket is a compact JWS (RFC 7515) with `alg` EdDSA (Ed25519, RFC 8037) and `typ`
//! `romevi-join+jwt`. Its claims:
//!
//! - `iss`: the portal (its public URL, as in the OAuth metadata);
//! - `aud`: the game server's sign-in key (64 hex), so only that server takes it;
//! - `sub`: the account id; `name`: the username; `nickname`; `roles`; `trusted`;
//! - `iat`, `exp` (one minute later) and `jti` (random, so a server takes each ticket once).
//!
//! The public keys are at `/api/v1/oauth/jwks` (RFC 7517, OKP keys). The signing key is made on
//! the first start and kept in the database; nothing needs configuring.
//!
//! The same key signs telemetry tokens (`typ` `romevi-telemetry+jwt`, `crate::telemetry`),
//! which only the portal reads back ([`Signer::verify`]). Their `typ` and `aud` differ from a
//! join ticket's, so neither is ever taken for the other.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Signer as _, SigningKey, VerifyingKey};
use rand::RngCore;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;

/// How long a join ticket holds, in seconds.
pub const TICKET_SECONDS: i64 = 60;
pub const TICKET_TYPE: &str = "romevi-join+jwt";
/// Bytes of the public key's SHA-256 that make its key id.
const KID_BYTES: usize = 8;
/// The longest token read; ours are far shorter.
const TOKEN_MAX: usize = 2048;
/// Random bytes in a ticket id.
const TICKET_ID_BYTES: usize = 16;

pub struct Signer {
    kid: String,
    key: SigningKey,
    /// Every key's public half, for the key set.
    published: Vec<(String, [u8; 32])>,
}

pub(super) fn kid_of(public: &[u8; 32]) -> String {
    hex::encode(&Sha256::digest(public)[..KID_BYTES])
}

/// A public key as a key set (RFC 7517, OKP keys) lists it.
pub(super) fn jwk(kid: &str, public: &[u8; 32]) -> Value {
    json!({ "kty": "OKP", "crv": "Ed25519", "alg": "EdDSA", "use": "sig", "kid": kid, "x": URL_SAFE_NO_PAD.encode(public) })
}

/// A compact JWS over `payload`, signed with `key`, with header `typ`.
pub(super) fn compact(key: &SigningKey, kid: &str, typ: &str, payload: &Value) -> String {
    let header = json!({ "alg": "EdDSA", "typ": typ, "kid": kid });
    let input = format!(
        "{}.{}",
        URL_SAFE_NO_PAD.encode(header.to_string()),
        URL_SAFE_NO_PAD.encode(payload.to_string())
    );
    let signature = key.sign(input.as_bytes());
    format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
}

impl Signer {
    /// The newest key in the database, made first if there is none.
    pub async fn load(db: &PgPool) -> anyhow::Result<Self> {
        let mut rows: Vec<(String, Vec<u8>)> =
            sqlx::query_as("SELECT kid, secret FROM signing_keys ORDER BY created_at DESC")
                .fetch_all(db)
                .await?;
        if rows.is_empty() {
            let mut secret = [0u8; 32];
            rand::thread_rng().fill_bytes(&mut secret);
            let public = SigningKey::from_bytes(&secret).verifying_key().to_bytes();
            sqlx::query(
                "INSERT INTO signing_keys (kid, secret) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(kid_of(&public))
            .bind(&secret[..])
            .execute(db)
            .await?;
            // Another instance may have made one at the same moment: take what is there.
            rows = sqlx::query_as("SELECT kid, secret FROM signing_keys ORDER BY created_at DESC")
                .fetch_all(db)
                .await?;
        }
        let mut keys = Vec::new();
        for (kid, secret) in rows {
            let secret: [u8; 32] = secret
                .try_into()
                .map_err(|_| anyhow::anyhow!("signing key {kid} is damaged"))?;
            keys.push((kid, SigningKey::from_bytes(&secret)));
        }
        let published = keys
            .iter()
            .map(|(kid, key)| (kid.clone(), key.verifying_key().to_bytes()))
            .collect();
        let (kid, key) = keys
            .into_iter()
            .next()
            .ok_or_else(|| anyhow::anyhow!("no signing key"))?;
        Ok(Self {
            kid,
            key,
            published,
        })
    }

    /// The key set (RFC 7517) servers check tickets with.
    pub fn jwks(&self) -> Value {
        let keys: Vec<Value> = self
            .published
            .iter()
            .map(|(kid, public)| jwk(kid, public))
            .collect();
        json!({ "keys": keys })
    }

    /// A join ticket: a compact JWS over `claims`.
    pub fn sign(&self, claims: &Value) -> String {
        self.sign_as(TICKET_TYPE, claims)
    }

    /// A compact JWS over `claims` with header `typ`.
    pub fn sign_as(&self, typ: &str, claims: &Value) -> String {
        compact(&self.key, &self.kid, typ, claims)
    }
}

impl Signer {
    /// The claims of a token this portal signed with header `typ`, if its signature checks
    /// against one of the keys. The caller checks the claims (`exp`, `aud`, …).
    pub fn verify(&self, token: &str, typ: &str) -> Option<Value> {
        if token.len() > TOKEN_MAX {
            return None;
        }
        let (input, signature) = token.rsplit_once('.')?;
        let (header, claims) = input.split_once('.')?;
        let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(header).ok()?).ok()?;
        if header["alg"] != "EdDSA" || header["typ"] != typ {
            return None;
        }
        let kid = header["kid"].as_str()?;
        let (_, public) = self.published.iter().find(|(key, _)| key == kid)?;
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).ok()?).ok()?;
        VerifyingKey::from_bytes(public)
            .ok()?
            .verify_strict(input.as_bytes(), &signature)
            .ok()?;
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(claims).ok()?).ok()
    }
}

/// A random ticket id.
pub fn ticket_id() -> String {
    let mut bytes = [0u8; TICKET_ID_BYTES];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Verifier;

    #[test]
    fn a_ticket_verifies_with_the_published_key() {
        let key = SigningKey::from_bytes(&[7; 32]);
        let public = key.verifying_key().to_bytes();
        let signer = Signer {
            kid: kid_of(&public),
            key,
            published: vec![(kid_of(&public), public)],
        };
        let ticket = signer.sign(&json!({ "sub": "x" }));
        let (input, signature) = ticket.rsplit_once('.').unwrap();
        let header: Value = serde_json::from_slice(
            &URL_SAFE_NO_PAD
                .decode(input.split('.').next().unwrap())
                .unwrap(),
        )
        .unwrap();
        assert_eq!(
            (header["alg"].as_str(), header["typ"].as_str()),
            (Some("EdDSA"), Some(TICKET_TYPE))
        );
        let jwk = &signer.jwks()["keys"][0];
        assert_eq!(jwk["kid"], header["kid"]);
        let public_x: [u8; 32] = URL_SAFE_NO_PAD
            .decode(jwk["x"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap();
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(signature).unwrap()).unwrap();
        VerifyingKey::from_bytes(&public_x)
            .unwrap()
            .verify(input.as_bytes(), &signature)
            .unwrap();
    }

    #[test]
    fn verify_takes_only_its_own_type_and_an_intact_signature() {
        let key = SigningKey::from_bytes(&[9; 32]);
        let public = key.verifying_key().to_bytes();
        let signer = Signer {
            kid: kid_of(&public),
            key,
            published: vec![(kid_of(&public), public)],
        };
        let token = signer.sign_as("romevi-telemetry+jwt", &json!({ "sub": "a" }));
        assert_eq!(
            signer.verify(&token, "romevi-telemetry+jwt").unwrap()["sub"],
            "a"
        );
        assert!(signer.verify(&token, TICKET_TYPE).is_none());
        let ticket = signer.sign(&json!({ "sub": "a" }));
        assert!(signer.verify(&ticket, "romevi-telemetry+jwt").is_none());
        // Claims changed after signing.
        let (head, rest) = token.split_once('.').unwrap();
        let (_, signature) = rest.split_once('.').unwrap();
        let forged = format!(
            "{head}.{}.{signature}",
            URL_SAFE_NO_PAD.encode(json!({ "sub": "b" }).to_string())
        );
        assert!(signer.verify(&forged, "romevi-telemetry+jwt").is_none());
        assert!(
            signer
                .verify("not.a.token", "romevi-telemetry+jwt")
                .is_none()
        );
    }
}
