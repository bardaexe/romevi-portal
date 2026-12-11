//! Secrets and keys.
//!
//! - Tokens (sessions, license keys, email links, OAuth state) are 32 random bytes from the OS,
//!   shown once and stored as their SHA-256. A plain hash is right for these: they are uniformly
//!   random, so nothing can be guessed from the digest, and lookups stay one index probe.
//! - Passwords are argon2id (OWASP's parameters), hashed off the async threads.
//! - Asset data keys are sealed with the master key (XChaCha20-Poly1305); a server receives a
//!   data key sealed again to a key its process made for that request (X25519 + HKDF), so a
//!   proxy in between, or a log, never sees one.

use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use rand::rngs::OsRng;
use rand::RngCore;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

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
    let params = Params::new(19 * 1024, 2, 1, None).expect("valid argon2 parameters");
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
}

pub async fn hash_password(password: Zeroizing<String>) -> anyhow::Result<String> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        argon2()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| anyhow::anyhow!("hashing failed: {e}"))
    })
    .await?
}

/// A hash to verify against when there is no account, so a missing account takes as long as a
/// wrong password and cannot be told apart by timing.
static DUMMY_HASH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let salt = SaltString::generate(&mut OsRng);
    argon2()
        .hash_password(b"no account has this password", &salt)
        .map(|h| h.to_string())
        .expect("dummy hash")
});

pub async fn verify_password(password: Zeroizing<String>, phc: Option<String>) -> anyhow::Result<bool> {
    tokio::task::spawn_blocking(move || {
        let (phc, real) = match phc {
            Some(phc) => (phc, true),
            None => (DUMMY_HASH.clone(), false),
        };
        let parsed = PasswordHash::new(&phc).map_err(|e| anyhow::anyhow!("stored hash unreadable: {e}"))?;
        Ok(argon2().verify_password(password.as_bytes(), &parsed).is_ok() && real)
    })
    .await?
}

/// Seals `plaintext` with `key`; the output is nonce (24 bytes) then ciphertext and tag.
pub fn seal(key: &[u8; 32], plaintext: &[u8], context: &[u8]) -> Vec<u8> {
    let cipher = XChaCha20Poly1305::new(key.into());
    let nonce = random_bytes::<24>();
    let mut out = nonce.to_vec();
    out.extend(
        cipher
            .encrypt(XNonce::from_slice(&nonce), Payload { msg: plaintext, aad: context })
            .expect("encryption cannot fail for in-memory input"),
    );
    out
}

pub fn open(key: &[u8; 32], sealed: &[u8], context: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>> {
    if sealed.len() < 24 + 16 {
        anyhow::bail!("sealed data too short");
    }
    let (nonce, body) = sealed.split_at(24);
    XChaCha20Poly1305::new(key.into())
        .decrypt(XNonce::from_slice(nonce), Payload { msg: body, aad: context })
        .map(Zeroizing::new)
        .map_err(|_| anyhow::anyhow!("sealed data failed authentication"))
}

/// Seals `secret` to a recipient's X25519 public key: an ephemeral key pair, HKDF-SHA256 of the
/// shared secret (salt: both public keys), XChaCha20-Poly1305. Output: ephemeral public key (32)
/// then `seal`'s output. The game server opens it with the private key it made for the request.
pub fn seal_to(recipient: &[u8; 32], secret: &[u8], context: &[u8]) -> Vec<u8> {
    use x25519_dalek::{EphemeralSecret, PublicKey};
    let ephemeral = EphemeralSecret::random_from_rng(OsRng);
    let ephemeral_public = PublicKey::from(&ephemeral);
    let shared = ephemeral.diffie_hellman(&PublicKey::from(*recipient));
    let key = derive(shared.as_bytes(), ephemeral_public.as_bytes(), recipient);
    let mut out = ephemeral_public.as_bytes().to_vec();
    out.extend(seal(&key, secret, context));
    out
}

fn derive(shared: &[u8; 32], sender: &[u8; 32], recipient: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    use hmac::{Hmac, Mac};
    type H = Hmac<Sha256>;
    // HKDF-SHA256, one block: extract with the two public keys as salt, expand with a label.
    let mut salt = [0u8; 64];
    salt[..32].copy_from_slice(sender);
    salt[32..].copy_from_slice(recipient);
    let mut extract = <H as Mac>::new_from_slice(&salt).expect("hmac key");
    extract.update(shared);
    let prk = extract.finalize().into_bytes();
    let mut expand = <H as Mac>::new_from_slice(&prk).expect("hmac key");
    expand.update(b"romevi-asset-key-1");
    expand.update(&[1]);
    let okm: [u8; 32] = expand.finalize().into_bytes().into();
    Zeroizing::new(okm)
}

/// Opens `seal_to`'s output (the game server side; here for tests and tooling).
pub fn open_from(private: &[u8; 32], sealed: &[u8], context: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>> {
    use x25519_dalek::{PublicKey, StaticSecret};
    if sealed.len() < 32 {
        anyhow::bail!("sealed data too short");
    }
    let (sender, rest) = sealed.split_at(32);
    let sender: [u8; 32] = sender.try_into()?;
    let secret = StaticSecret::from(*private);
    let recipient = PublicKey::from(&secret);
    let shared = secret.diffie_hellman(&PublicKey::from(sender));
    let key = derive(shared.as_bytes(), &sender, recipient.as_bytes());
    open(&key, rest, context)
}

/// Compares two digests in constant time.
pub fn same(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_data_opens_only_with_its_key_and_context() {
        let key = [1u8; 32];
        let sealed = seal(&key, b"data key", b"asset:1");
        assert_eq!(open(&key, &sealed, b"asset:1").unwrap().as_slice(), b"data key");
        assert!(open(&key, &sealed, b"asset:2").is_err());
        assert!(open(&[2u8; 32], &sealed, b"asset:1").is_err());
    }

    #[test]
    fn a_key_sealed_to_a_server_opens_with_its_private_key() {
        let private = [9u8; 32];
        let public = x25519_dalek::PublicKey::from(&x25519_dalek::StaticSecret::from(private));
        let sealed = seal_to(public.as_bytes(), b"secret", b"ctx");
        assert_eq!(open_from(&private, &sealed, b"ctx").unwrap().as_slice(), b"secret");
        assert!(open_from(&[8u8; 32], &sealed, b"ctx").is_err());
    }

    #[tokio::test]
    async fn passwords_verify() {
        let hash = hash_password(Zeroizing::new("correct horse".into())).await.unwrap();
        assert!(verify_password(Zeroizing::new("correct horse".into()), Some(hash.clone())).await.unwrap());
        assert!(!verify_password(Zeroizing::new("wrong".into()), Some(hash)).await.unwrap());
        assert!(!verify_password(Zeroizing::new("anything".into()), None).await.unwrap());
    }

    #[test]
    fn tokens_are_distinct_and_prefixed() {
        let (a, da) = token("romevi_sk_");
        let (b, _) = token("romevi_sk_");
        assert!(a.starts_with("romevi_sk_") && a != b);
        assert!(same(&da, &sha256(a.as_bytes())));
    }
}
