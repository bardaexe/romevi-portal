// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The probe of session protocol 17 servers: QUIC on the server's UDP port, ALPN `romevi/1`,
//! TLS 1.3 with the server key the server reported pinned, then `PUBLIC 1` on a stream.
//!
//! **The pin.** A server's key is its **fingerprint**: SHA-256 of its certificate's
//! SubjectPublicKeyInfo (an Ed25519 key), 32 bytes. Certificate dates and names are never
//! checked; the key is, in constant time, and so is the TLS 1.3 CertificateVerify signature, so a
//! server that copies another's certificate without its private key fails too. Either failure is
//! [`IDENTITY_MISMATCH`]. No SNI, no session resumption, no early data.
//!
//! **Endpoints.** One client endpoint (one UDP socket) per address family, made on first use and
//! shared by every probe of the instance ([`Endpoints`], in `AppState`); a server on this machine
//! (the tests') is probed from one on the loopback.
//!
//! **Key log.** With `ROMEVI_KEYLOGFILE=<path>` in the API's environment, the probe's TLS secrets
//! are appended to that file in the NSS key log format, which Wireshark reads to decrypt QUIC.
//! Off by default; a warning is logged when it is on.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use quinn::{ConnectionError, TransportErrorCode, VarInt};
use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::CryptoProvider;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{CertificateError, DigitallySignedStruct, SignatureScheme};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use super::{CLOSED, IDENTITY_MISMATCH, NO_ANSWER_ON_UDP, NOT_ROMEVI, REFUSED, TIMED_OUT, ask};

/// The ALPN of every ROME VI connection: the stream and datagram layout, not the protocol version.
pub const ALPN: &[u8] = b"romevi/1";
/// The name given to the TLS stack. Not sent (no SNI) and never checked.
const SERVER_NAME: &str = "romevi.server";
/// TLS alert `no_application_protocol` as a QUIC error: the server speaks another layout.
const NO_APPLICATION_PROTOCOL: u8 = 120;

/// The probe's QUIC client endpoints, one per address family, made on first use, and one more per
/// family on the loopback for a server on this machine (only the tests' servers are there).
#[derive(Default)]
pub struct Endpoints {
    v4: Mutex<Option<quinn::Endpoint>>,
    v6: Mutex<Option<quinn::Endpoint>>,
    v4_loopback: Mutex<Option<quinn::Endpoint>>,
    v6_loopback: Mutex<Option<quinn::Endpoint>>,
}

impl Endpoints {
    fn get(&self, remote: SocketAddr) -> std::io::Result<quinn::Endpoint> {
        let local = local_toward(remote);
        let slot = match (local.is_ipv4(), local.ip().is_loopback()) {
            (true, false) => &self.v4,
            (false, false) => &self.v6,
            (true, true) => &self.v4_loopback,
            (false, true) => &self.v6_loopback,
        };
        let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(endpoint) = slot.as_ref() {
            return Ok(endpoint.clone());
        }
        let endpoint = quinn::Endpoint::client(local)?;
        *slot = Some(endpoint.clone());
        Ok(endpoint)
    }
}

/// The local address a probe toward `remote` binds (any free port): the loopback of its family for
/// a server on this machine (a socket there is never offered to a desktop firewall, so the tests
/// ask for no permission), every address of its family otherwise.
fn local_toward(remote: SocketAddr) -> SocketAddr {
    let ip: std::net::IpAddr = match remote.ip() {
        std::net::IpAddr::V4(v4) if v4.is_loopback() => Ipv4Addr::LOCALHOST.into(),
        std::net::IpAddr::V6(v6) if v6.is_loopback() => Ipv6Addr::LOCALHOST.into(),
        std::net::IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        std::net::IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    SocketAddr::new(ip, 0)
}

/// SHA-256 of a DER certificate's SubjectPublicKeyInfo (outer SEQUENCE included), or `None` if it
/// does not parse.
pub fn fingerprint(certificate: &[u8]) -> Option<[u8; 32]> {
    let der = CertificateDer::from(certificate);
    let certificate = webpki::EndEntityCert::try_from(&der).ok()?;
    Some(Sha256::digest(certificate.subject_public_key_info().as_ref()).into())
}

/// *ring*, as the rest of the portal's TLS. It has no post-quantum key exchange, which the probe
/// does not need: it sends `PUBLIC 1` and reads a public answer, nothing secret.
#[allow(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    static PROVIDER: OnceLock<Arc<CryptoProvider>> = OnceLock::new();
    PROVIDER
        .get_or_init(|| Arc::new(rustls::crypto::ring::default_provider()))
        .clone()
}

/// The verifier: the pinned key, and the TLS 1.3 signature made with it.
#[derive(Debug)]
struct Pin {
    key: [u8; 32],
    provider: Arc<CryptoProvider>,
    /// Set when the server was refused, to tell that apart from other handshake failures.
    refused: Arc<AtomicBool>,
}

impl Pin {
    fn refuse(&self) -> rustls::Error {
        self.refused.store(true, Ordering::Relaxed);
        rustls::Error::InvalidCertificate(CertificateError::ApplicationVerificationFailure)
    }
}

impl ServerCertVerifier for Pin {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        match fingerprint(end_entity) {
            Some(key) if bool::from(key.ct_eq(&self.key)) => Ok(ServerCertVerified::assertion()),
            _ => Err(self.refuse()),
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &CertificateDer<'_>,
        _dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        // QUIC is TLS 1.3 only.
        Err(self.refuse())
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(
            message,
            cert,
            dss,
            &self.provider.signature_verification_algorithms,
        )
        .map_err(|_| self.refuse())
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// `ROMEVI_KEYLOGFILE`: TLS secrets in the NSS key log format.
#[derive(Debug)]
struct KeyLogFile(Mutex<File>);

impl rustls::KeyLog for KeyLogFile {
    fn log(&self, label: &str, client_random: &[u8], secret: &[u8]) {
        let line = format!(
            "{label} {} {}\n",
            hex::encode(client_random),
            hex::encode(secret)
        );
        let mut file = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = file.write_all(line.as_bytes());
    }
}

/// The key log, when `ROMEVI_KEYLOGFILE` names a file; opened once.
fn key_log() -> Option<Arc<dyn rustls::KeyLog>> {
    static KEY_LOG: OnceLock<Option<Arc<KeyLogFile>>> = OnceLock::new();
    let log = KEY_LOG.get_or_init(|| {
        let path = std::env::var_os("ROMEVI_KEYLOGFILE").filter(|path| !path.is_empty())?;
        let shown = std::path::Path::new(&path).display().to_string();
        match OpenOptions::new().create(true).append(true).open(&path) {
            Ok(file) => {
                tracing::warn!(
                    "TLS keys are written to {shown}; anyone with that file can read the probe's traffic"
                );
                Some(Arc::new(KeyLogFile(Mutex::new(file))))
            }
            Err(error) => {
                tracing::warn!(%error, "ROMEVI_KEYLOGFILE: could not open {shown}");
                None
            }
        }
    });
    log.clone().map(|log| log as Arc<dyn rustls::KeyLog>)
}

/// A client configuration for one probe: TLS 1.3, the ALPN, `key` pinned, no SNI, no resumption
/// and no early data; `refused` is set if the server's key or signature is refused.
fn client_config(
    key: [u8; 32],
    refused: Arc<AtomicBool>,
    timeout: Duration,
) -> Result<quinn::ClientConfig, &'static str> {
    let provider = provider();
    let mut tls = rustls::ClientConfig::builder_with_provider(provider.clone())
        .with_protocol_versions(&[&rustls::version::TLS13])
        .map_err(|_| "connection failed")?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Pin {
            key,
            provider,
            refused,
        }))
        .with_no_client_auth();
    tls.alpn_protocols = vec![ALPN.to_vec()];
    tls.enable_sni = false;
    tls.enable_early_data = false;
    tls.resumption = rustls::client::Resumption::disabled();
    if let Some(log) = key_log() {
        tls.key_log = log;
    }
    let crypto =
        quinn::crypto::rustls::QuicClientConfig::try_from(tls).map_err(|_| "connection failed")?;
    let mut transport = quinn::TransportConfig::default();
    transport
        .max_idle_timeout(quinn::IdleTimeout::try_from(timeout).ok())
        .max_concurrent_bidi_streams(VarInt::from_u32(0))
        .max_concurrent_uni_streams(VarInt::from_u32(0))
        .datagram_receive_buffer_size(None);
    let mut config = quinn::ClientConfig::new(Arc::new(crypto));
    config.transport_config(Arc::new(transport));
    Ok(config)
}

/// Why a QUIC connection failed, in a few words.
fn connection_reason(error: &ConnectionError) -> &'static str {
    match error {
        ConnectionError::TimedOut => NO_ANSWER_ON_UDP,
        ConnectionError::ConnectionClosed(close)
            if close.error_code == TransportErrorCode::crypto(NO_APPLICATION_PROTOCOL) =>
        {
            NOT_ROMEVI
        }
        ConnectionError::ConnectionClosed(close)
            if close.error_code == TransportErrorCode::CONNECTION_REFUSED =>
        {
            REFUSED
        }
        ConnectionError::VersionMismatch => NOT_ROMEVI,
        ConnectionError::ApplicationClosed(_) => CLOSED,
        ConnectionError::Reset => "connection reset",
        _ => "connection failed",
    }
}

/// The exchange itself, with no address check: a QUIC connection with `key` pinned, `PUBLIC 1`
/// on a stream, and the first line back must start with `SERVER 1 `. `timeout` bounds the
/// handshake, and separately the answer.
pub async fn exchange(
    endpoints: &Endpoints,
    address: SocketAddr,
    key: [u8; 32],
    timeout: Duration,
) -> Result<(), &'static str> {
    let endpoint = endpoints.get(address).map_err(|error| {
        tracing::warn!(%error, "could not open the probe's UDP socket");
        "connection failed"
    })?;
    let refused = Arc::new(AtomicBool::new(false));
    let config = client_config(key, refused.clone(), timeout)?;
    let connecting = endpoint
        .connect_with(config, address, SERVER_NAME)
        .map_err(|_| "connection failed")?;
    let connection = match tokio::time::timeout(timeout, connecting).await {
        Err(_) => return Err(NO_ANSWER_ON_UDP),
        Ok(Err(_)) if refused.load(Ordering::Relaxed) => return Err(IDENTITY_MISMATCH),
        Ok(Err(error)) => return Err(connection_reason(&error)),
        Ok(Ok(connection)) => connection,
    };
    let result = tokio::time::timeout(timeout, async {
        let (mut send, mut recv) = connection
            .open_bi()
            .await
            .map_err(|error| connection_reason(&error))?;
        ask(&mut recv, &mut send).await
    })
    .await
    .unwrap_or(Err(TIMED_OUT));
    connection.close(VarInt::from_u32(0), b"");
    result
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::TIMEOUT;
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// What a fake server does with `PUBLIC 1`.
    #[derive(Clone, Copy)]
    pub(in crate::features::reachability) enum Answer {
        /// Writes these bytes.
        Line(&'static [u8]),
        /// Says nothing (the connection stays up).
        Silent,
    }

    /// A fake protocol 17 server on loopback: QUIC with an Ed25519 certificate.
    pub(in crate::features::reachability) struct Fake {
        pub address: SocketAddr,
        /// Its key's fingerprint, as it would report it to the portal.
        pub key: [u8; 32],
        accepted: Arc<AtomicUsize>,
        endpoint: quinn::Endpoint,
        task: tokio::task::JoinHandle<()>,
    }

    /// The server's certificate, always.
    #[derive(Debug)]
    struct Always(Arc<rustls::sign::CertifiedKey>);

    impl rustls::server::ResolvesServerCert for Always {
        fn resolve(
            &self,
            _hello: rustls::server::ClientHello<'_>,
        ) -> Option<Arc<rustls::sign::CertifiedKey>> {
            Some(self.0.clone())
        }
    }

    fn ed25519() -> rcgen::KeyPair {
        rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap()
    }

    impl Fake {
        pub async fn start(answer: Answer) -> Self {
            let key = ed25519();
            Self::with(answer, ALPN, &key, &key).await
        }

        /// A server whose certificate holds `certified`'s public key but which signs the
        /// handshake with `signer`, offering `alpn`.
        async fn with(
            answer: Answer,
            alpn: &[u8],
            certified: &rcgen::KeyPair,
            signer: &rcgen::KeyPair,
        ) -> Self {
            let certificate = rcgen::CertificateParams::new(vec![SERVER_NAME.into()])
                .unwrap()
                .self_signed(certified)
                .unwrap();
            let der = certificate.der().clone();
            let key = fingerprint(&der).unwrap();
            let signing = provider()
                .key_provider
                .load_private_key(rustls::pki_types::PrivateKeyDer::Pkcs8(
                    signer.serialize_der().into(),
                ))
                .unwrap();
            let certified = rustls::sign::CertifiedKey::new(vec![der], signing);
            let mut tls = rustls::ServerConfig::builder_with_provider(provider())
                .with_protocol_versions(&[&rustls::version::TLS13])
                .unwrap()
                .with_no_client_auth()
                .with_cert_resolver(Arc::new(Always(Arc::new(certified))));
            tls.alpn_protocols = vec![alpn.to_vec()];
            let crypto = quinn::crypto::rustls::QuicServerConfig::try_from(tls).unwrap();
            let config = quinn::ServerConfig::with_crypto(Arc::new(crypto));
            let endpoint =
                quinn::Endpoint::server(config, SocketAddr::from((Ipv4Addr::LOCALHOST, 0)))
                    .unwrap();
            let address = endpoint.local_addr().unwrap();
            let accepted = Arc::new(AtomicUsize::new(0));
            let task = tokio::spawn({
                let endpoint = endpoint.clone();
                let accepted = accepted.clone();
                async move {
                    while let Some(incoming) = endpoint.accept().await {
                        accepted.fetch_add(1, Ordering::SeqCst);
                        tokio::spawn(serve(incoming, answer));
                    }
                }
            });
            Fake {
                address,
                key,
                accepted,
                endpoint,
                task,
            }
        }

        /// The connections that reached it.
        pub fn connections(&self) -> usize {
            self.accepted.load(Ordering::SeqCst)
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            self.endpoint.close(VarInt::from_u32(0), b"");
            self.task.abort();
        }
    }

    async fn serve(incoming: quinn::Incoming, answer: Answer) {
        let Ok(connection) = incoming.await else {
            return;
        };
        let Ok((mut send, mut recv)) = connection.accept_bi().await else {
            return;
        };
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        while matches!(recv.read(&mut byte).await, Ok(Some(1))) && byte[0] != b'\n' {
            line.push(byte[0]);
        }
        assert_eq!(line, b"PUBLIC 1");
        match answer {
            Answer::Line(bytes) => {
                let _ = send.write_all(bytes).await;
                let _ = send.finish();
                connection.closed().await;
            }
            Answer::Silent => tokio::time::sleep(Duration::from_secs(30)).await,
        }
    }

    const SHORT: Duration = Duration::from_millis(1500);

    #[test]
    fn the_fingerprint_is_sha256_of_the_public_key_info() {
        // An Ed25519 SubjectPublicKeyInfo: SEQUENCE { SEQUENCE { OID 1.3.101.112 }, BIT STRING
        // key }, 44 bytes, as servers hash it.
        let key = ed25519();
        let mut spki = vec![
            0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00,
        ];
        spki.extend_from_slice(key.public_key_raw());
        let certificate = rcgen::CertificateParams::new(vec![SERVER_NAME.into()])
            .unwrap()
            .self_signed(&key)
            .unwrap();
        let expected: [u8; 32] = Sha256::digest(&spki).into();
        assert_eq!(fingerprint(certificate.der()), Some(expected));
        assert_eq!(fingerprint(b"not a certificate"), None);
    }

    #[tokio::test]
    async fn a_server_with_the_reported_key_is_reachable() {
        let fake = Fake::start(Answer::Line(b"SERVER 1 eyJuYW1lIjoiTGVvbmlkYSJ9\n")).await;
        let endpoints = Endpoints::default();
        assert_eq!(
            exchange(&endpoints, fake.address, fake.key, SHORT).await,
            Ok(())
        );
        // The endpoint is kept for the next probe.
        assert_eq!(
            exchange(&endpoints, fake.address, fake.key, SHORT).await,
            Ok(())
        );
        assert_eq!(fake.connections(), 2);
    }

    #[tokio::test]
    async fn the_answer_may_be_long() {
        let mut long = b"SERVER 1 ".to_vec();
        long.extend(std::iter::repeat_n(b'A', 8000));
        long.push(b'\n');
        let fake = Fake::start(Answer::Line(Box::leak(long.into_boxed_slice()))).await;
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
            Ok(())
        );
    }

    #[tokio::test]
    async fn another_key_is_an_identity_mismatch() {
        let fake = Fake::start(Answer::Line(b"SERVER 1 e30\n")).await;
        let mut other = fake.key;
        other[0] ^= 1;
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, other, SHORT).await,
            Err(IDENTITY_MISMATCH)
        );
    }

    #[tokio::test]
    async fn the_right_key_with_a_bad_signature_is_an_identity_mismatch() {
        // The certificate is the pinned key's, but the handshake is signed with another key: a
        // copied certificate without its private key.
        let (certified, signer) = (ed25519(), ed25519());
        let fake = Fake::with(Answer::Line(b"SERVER 1 e30\n"), ALPN, &certified, &signer).await;
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
            Err(IDENTITY_MISMATCH)
        );
    }

    #[tokio::test]
    async fn another_layout_is_not_a_rome_vi_server() {
        let key = ed25519();
        let fake = Fake::with(Answer::Line(b"SERVER 1 e30\n"), b"h3", &key, &key).await;
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
            Err(NOT_ROMEVI)
        );
    }

    #[tokio::test]
    async fn another_answer_is_not_a_rome_vi_server() {
        for answer in [
            &b"SERVER 2 e30\n"[..],
            b"ERROR unknown request\n",
            b"SERVER 1\n",
        ] {
            let fake = Fake::start(Answer::Line(answer)).await;
            assert_eq!(
                exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
                Err(NOT_ROMEVI),
                "{}",
                String::from_utf8_lossy(answer)
            );
        }
        let fake = Fake::start(Answer::Line(b"")).await;
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
            Err(CLOSED)
        );
    }

    #[tokio::test]
    async fn a_silent_server_times_out() {
        let fake = Fake::start(Answer::Silent).await;
        let started = std::time::Instant::now();
        assert_eq!(
            exchange(&Endpoints::default(), fake.address, fake.key, SHORT).await,
            Err(TIMED_OUT)
        );
        assert!(started.elapsed() < TIMEOUT);
    }

    #[tokio::test]
    async fn nothing_on_the_udp_port_is_no_answer() {
        // A UDP socket that never answers: the handshake gets nothing back.
        let silent = tokio::net::UdpSocket::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let address = silent.local_addr().unwrap();
        let started = std::time::Instant::now();
        assert_eq!(
            exchange(&Endpoints::default(), address, [7; 32], SHORT).await,
            Err(NO_ANSWER_ON_UDP)
        );
        assert!(started.elapsed() < TIMEOUT);
    }

    #[test]
    fn a_server_on_this_machine_is_probed_from_the_loopback() {
        let local = |server: &str| local_toward(server.parse().unwrap()).to_string();
        assert_eq!(local("127.0.0.1:46060"), "127.0.0.1:0");
        assert_eq!(local("[::1]:46060"), "[::1]:0");
        for elsewhere in ["203.0.113.7:46060", "[2001:db8::1]:46060"] {
            let server: SocketAddr = elsewhere.parse().unwrap();
            let bound = local_toward(server);
            assert!(bound.ip().is_unspecified(), "{elsewhere}");
            assert_eq!((bound.is_ipv4(), bound.port()), (server.is_ipv4(), 0));
        }
    }
}
