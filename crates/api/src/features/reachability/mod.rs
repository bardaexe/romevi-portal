// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Whether players can reach a server. The public list shows a server only when the portal itself
//! got through to it from the internet, or when its router can be punched through (`punches`),
//! so players do not see a server they cannot join.
//!
//! **The probe.** Session protocol 17 servers speak QUIC on one UDP port ([`quic`]): the portal
//! connects to the lease's address and port with the server key the server reported
//! (`POST /game/session`) pinned, opens a stream, sends `PUBLIC 1`, and reads the first line back:
//! a ROME VI server answers `SERVER 1 <base64 JSON>` (what launchers read before joining). A
//! server that shows another key is `identity mismatch`. So a listed server is one whose UDP port
//! is open to the internet and whose key is the one the portal hands to players. Connecting and answering
//! each get five seconds; no more than a few KB are read.
//!
//! **When.** Right after a session starts (so a new server shows within seconds), then about once
//! a minute while the lease lives. Every API instance runs the loop: each claims the leases that
//! are due with one `UPDATE … RETURNING` (`FOR UPDATE SKIP LOCKED`), so a lease is probed by one
//! instance at a time. The same statement says when the next lease is due, and the loop sleeps
//! until then; with no live lease it waits for the next session or heartbeat ([`lease_seen`]),
//! so an idle portal asks the database nothing. At most [`IN_FLIGHT`] probes run at once per
//! instance.
//!
//! **Never inside.** The address is where the game server's request came from, but it is checked
//! before connecting: private, loopback, link-local, shared (CGNAT), multicast, unspecified,
//! documentation and other special-purpose addresses, IPv4 or IPv6, are never probed. They count
//! as not reachable (`private address`), and the portal cannot be made to reach into a private
//! network.
//!
//! **Relayed servers.** A server behind its owner's relay (`hosting`) is probed at the relay's
//! address, with its own key pinned: that proves the relay really fronts this server. Until a
//! heartbeat names the relay, its lease has the [`UNPLACED`] address, which is never probed or
//! claimed; it records [`WAITING_FOR_RELAY`] instead.

pub mod quic;
mod store;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

use crate::state::AppState;

pub use quic::Endpoints;
pub use store::{Claimed, PROBE_EVERY_SECONDS, claim, record};

/// Hex digits in a server key (32 bytes).
const KEY_HEX_DIGITS: usize = 64;
/// Bytes read from the server at a time.
const READ_CHUNK: usize = 1024;
/// Room set aside for the server's answer at first.
const ANSWER_CAPACITY: usize = 256;

/// The connect timeout, and separately the timeout for the answer.
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// Probes in flight at once, per instance.
pub const IN_FLIGHT: usize = 32;
/// The least wait between two rounds of the probe loop.
const TICK: Duration = Duration::from_secs(10);
/// The wait until the leases a round claimed are due again.
const PROBE_EVERY: Duration = Duration::from_secs(PROBE_EVERY_SECONDS as u64);
/// The most bytes read from a server.
const ANSWER_LIMIT: usize = 4096;
const REQUEST: &[u8] = b"PUBLIC 1\n";
const ANSWER: &[u8] = b"SERVER 1 ";
/// The first session protocol on QUIC, with a server key.
pub const QUIC_PROTOCOL: u32 = 17;

/// The SQL condition (on the lease `l`) under which a server is reached from outside: a live
/// lease whose last successful probe is under three minutes old.
pub const REACHED: &str =
    "(l.expires_at > now() AND l.reachable_at > now() - interval '3 minutes')";

/// The SQL condition (on the lease `l`) under which a server is online for players: a live lease,
/// and either reached by the probe, or behind a router players can punch through (its heartbeat
/// names the port outside, which two STUN servers saw the same: `punches`).
pub const LISTED: &str = "(l.expires_at > now() AND (l.reachable_at > now() - interval '3 minutes' \
    OR l.outside_port IS NOT NULL))";

/// The SQL value (on the lease `l`): the seconds until what [`LISTED`], [`PLAYER_PORT`] and
/// [`PUNCH`] say of the lease can change with time alone (its lease or its last probe running
/// out).
pub const SETTLED_SECONDS: &str = "extract(epoch FROM least(l.expires_at, \
    CASE WHEN l.reachable_at > now() - interval '3 minutes' \
    THEN l.reachable_at + interval '3 minutes' END) - now())::float8";

/// The SQL value (on the lease `l`) of the port players connect to: the server's own when the
/// probe reached it, else the port its router shows outside.
pub const PLAYER_PORT: &str = "(CASE WHEN l.reachable_at > now() - interval '3 minutes' \
    THEN l.port ELSE coalesce(l.outside_port, l.port) END)";

/// The SQL value (on the lease `l`): players punch through the server's router to join (the probe
/// did not reach it lately). Never for a relayed server.
pub const PUNCH: &str =
    "(NOT l.relayed AND NOT coalesce(l.reachable_at > now() - interval '3 minutes', false))";

/// The address of a relayed lease whose relay is not known (yet): the unspecified address, which
/// is never probed, claimed for a probe or listed.
pub const UNPLACED: &str = "0.0.0.0";

pub const PRIVATE: &str = "private address";
pub const TIMED_OUT: &str = "timed out";
pub const REFUSED: &str = "refused";
pub const NOT_ROMEVI: &str = "not a ROME VI server";
pub const CLOSED: &str = "closed without answering";
/// QUIC: the server showed a key other than the one it reported to the portal.
pub const IDENTITY_MISMATCH: &str = "identity mismatch";
/// QUIC: nothing came back on the UDP port within the connect timeout.
pub const NO_ANSWER_ON_UDP: &str = "no answer on UDP";
/// A protocol 17 lease without a key (the session refuses that; never expected).
pub const NO_KEY: &str = "no server key";
/// A relayed server that has not named its relay yet (or none is up): nothing to probe.
pub const WAITING_FOR_RELAY: &str = "waiting for the relay";

/// The session protocol a lease's `version` names (`"17"`), if it is a number.
pub fn protocol(version: &str) -> Option<u32> {
    version.trim().parse().ok()
}

/// A server key as servers report it: 64 hex digits (either case), as its 32 bytes.
pub fn parse_key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != KEY_HEX_DIGITS {
        return None;
    }
    let mut key = [0u8; 32];
    hex::decode_to_slice(text, &mut key).ok()?;
    Some(key)
}

/// Whether an address is on the public internet. Everything special-purpose is not: private,
/// loopback, link-local, shared (CGNAT), multicast, unspecified, broadcast, documentation,
/// benchmarking and reserved ranges, IPv4 and IPv6. IPv6 addresses that carry an IPv4 address
/// (mapped, NAT64, 6to4) are judged by that address.
pub fn is_public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(address) => public_v4(address),
        IpAddr::V6(address) => public_v6(address),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [first, second, third, _] = ip.octets();
    let special = first == 0 // 0.0.0.0/8: this network, unspecified
        || first == 10 // 10.0.0.0/8: private
        || (first == 100 && (64..128).contains(&second)) // 100.64.0.0/10: shared (CGNAT)
        || first == 127 // 127.0.0.0/8: loopback
        || (first == 169 && second == 254) // 169.254.0.0/16: link-local
        || (first == 172 && (16..32).contains(&second)) // 172.16.0.0/12: private
        || (first == 192 && second == 0 && third == 0) // 192.0.0.0/24: IETF protocol assignments
        || (first == 192 && second == 0 && third == 2) // 192.0.2.0/24: documentation (TEST-NET-1)
        || (first == 192 && second == 88 && third == 99) // 192.88.99.0/24: 6to4 relay anycast (deprecated)
        || (first == 192 && second == 168) // 192.168.0.0/16: private
        || (first == 198 && (second == 18 || second == 19)) // 198.18.0.0/15: benchmarking
        || (first == 198 && second == 51 && third == 100) // 198.51.100.0/24: documentation (TEST-NET-2)
        || (first == 203 && second == 0 && third == 113) // 203.0.113.0/24: documentation (TEST-NET-3)
        || first >= 224; // 224.0.0.0/4 multicast, 240.0.0.0/4 reserved, 255.255.255.255 broadcast
    !special
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(mapped) = ip.to_ipv4_mapped() {
        // ::ffff:0:0/96
        return public_v4(mapped);
    }
    let segments = ip.segments();
    let low32 = |high: u16, low: u16| Ipv4Addr::from((u32::from(high) << 16) | u32::from(low));
    if segments[0] == 0x64 && segments[1] == 0xff9b && segments[2..6] == [0, 0, 0, 0] {
        // 64:ff9b::/96: NAT64, the IPv4 address in the last 32 bits.
        return public_v4(low32(segments[6], segments[7]));
    }
    if segments[0] == 0x2002 {
        // 2002::/16: 6to4, the IPv4 address in the next 32 bits.
        return public_v4(low32(segments[1], segments[2]));
    }
    // Only global unicast (2000::/3) is on the internet. That leaves out ::, ::1, IPv4-compatible
    // addresses, 64:ff9b:1::/48, 100::/64, 5f00::/16, fc00::/7 (unique local), fe80::/10
    // (link-local), fec0::/10 (site-local) and ff00::/8 (multicast).
    let global = (segments[0] & 0xe000) == 0x2000;
    let special = (segments[0] == 0x2001 && segments[1] < 0x0200) // 2001::/23: IETF protocol assignments
        || (segments[0] == 0x2001 && segments[1] == 0x0db8) // 2001:db8::/32: documentation
        || (segments[0] == 0x3fff && segments[1] < 0x1000); // 3fff::/20: documentation
    global && !special
}

/// Why a connection or a stream failed, in a few words.
fn io_reason(error: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::ConnectionRefused => REFUSED,
        ErrorKind::TimedOut => TIMED_OUT,
        ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted => "connection reset",
        ErrorKind::HostUnreachable | ErrorKind::NetworkUnreachable => "unreachable",
        _ => "connection failed",
    }
}

/// Probes a server: `Ok` when it answers as a ROME VI server, else the reason. It is reached over
/// QUIC with `key` pinned. Private and other special-purpose addresses are never contacted; the
/// unspecified address is a relayed server waiting for its relay.
pub async fn probe(
    endpoints: &Endpoints,
    address: SocketAddr,
    key: Option<[u8; 32]>,
) -> Result<(), &'static str> {
    let address = SocketAddr::new(address.ip().to_canonical(), address.port());
    if address.ip().is_unspecified() {
        return Err(WAITING_FOR_RELAY);
    }
    if !is_public(address.ip()) {
        return Err(PRIVATE);
    }
    let key = key.ok_or(NO_KEY)?;
    quic::exchange(endpoints, address, key, TIMEOUT).await
}

/// `PUBLIC 1` out, and the first line back must start with `SERVER 1 `. Reads no more than
/// [`ANSWER_LIMIT`] bytes, and decides as soon as the first bytes say it.
async fn ask<R, W>(reader: &mut R, writer: &mut W) -> Result<(), &'static str>
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    writer
        .write_all(REQUEST)
        .await
        .map_err(|error| io_reason(&error))?;
    writer.flush().await.map_err(|error| io_reason(&error))?;
    let mut answer = Vec::with_capacity(ANSWER_CAPACITY);
    let mut chunk = [0u8; READ_CHUNK];
    loop {
        let room = (ANSWER_LIMIT - answer.len()).min(chunk.len());
        let read = reader
            .read(&mut chunk[..room])
            .await
            .map_err(|error| io_reason(&error))?;
        if read == 0 {
            return Err(if answer.is_empty() {
                CLOSED
            } else {
                NOT_ROMEVI
            });
        }
        answer.extend_from_slice(&chunk[..read]);
        let line_end = answer.iter().position(|&byte| byte == b'\n');
        let line = &answer[..line_end.unwrap_or(answer.len())];
        if line.len() >= ANSWER.len() {
            return if line.starts_with(ANSWER) {
                Ok(())
            } else {
                Err(NOT_ROMEVI)
            };
        }
        // A shorter line: finished, or already not the answer, or too long a wait for it.
        if line_end.is_some() || !ANSWER.starts_with(line) || answer.len() >= ANSWER_LIMIT {
            return Err(NOT_ROMEVI);
        }
    }
}

/// A lease due for a probe.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Due {
    pub server_id: Uuid,
    pub address: String,
    pub port: i32,
    /// The session protocol the server reported.
    pub version: String,
    /// The server key it reported (32 bytes), if any.
    pub transport_key: Option<Vec<u8>>,
}

/// A session started or a heartbeat came: a lease lives, so the probe loop must not stay parked.
pub fn lease_seen(state: &AppState) {
    state.leases_seen.notify_one();
}

/// Probes one lease and stores the result. Waits for a free slot first.
pub async fn check(state: AppState, due: Due) {
    let Ok(_slot) = state.probes.acquire().await else {
        return;
    };
    let key = due
        .transport_key
        .as_deref()
        .and_then(|key| <[u8; 32]>::try_from(key).ok());
    let result = match (due.address.parse::<IpAddr>(), u16::try_from(due.port)) {
        (Ok(ip), Ok(port)) => probe(&state.quic, SocketAddr::new(ip, port), key).await,
        _ => Err(PRIVATE),
    };
    match record(&state.db, &due, result).await {
        // Listed now: show it at once on this instance; the others hear of it from the database.
        Ok(true) => crate::features::listing::changed(&state).await,
        Ok(false) => {}
        Err(error) => {
            tracing::warn!(%error, server_id = %due.server_id, "could not store a probe's result")
        }
    }
}

/// How long to wait for the next round: until the next lease is due (those just claimed are due
/// again in [`PROBE_EVERY`]), never under [`TICK`]. None: no lease is live.
fn next_wait(claimed_any: bool, next_in: Option<Duration>) -> Option<Duration> {
    let again = claimed_any.then_some(PROBE_EVERY);
    let least = match (again, next_in) {
        (Some(again), Some(next)) => Some(again.min(next)),
        (again, next) => again.or(next),
    };
    least.map(|wait| wait.max(TICK))
}

/// Probes every live lease about once a minute, in batches of [`IN_FLIGHT`]. Parked while no lease
/// lives, and after a database error until a heartbeat (which only succeeds once the database is
/// back).
pub async fn run(state: AppState) {
    loop {
        match round(&state).await {
            Ok(Some(wait)) => tokio::time::sleep(wait).await,
            Ok(None) => state.leases_seen.notified().await,
            Err(error) => {
                tracing::warn!(%error, "could not claim servers to probe");
                tokio::time::sleep(TICK).await;
                state.leases_seen.notified().await;
            }
        }
    }
}

/// Claims and probes the leases due, again while a batch was full; how long until the next round.
async fn round(state: &AppState) -> sqlx::Result<Option<Duration>> {
    let mut claimed_any = false;
    loop {
        let claimed = claim(&state.db, IN_FLIGHT as i64).await?;
        let full = claimed.due.len() >= IN_FLIGHT;
        claimed_any |= !claimed.due.is_empty();
        futures::future::join_all(claimed.due.into_iter().map(|due| check(state.clone(), due)))
            .await;
        if !full {
            return Ok(next_wait(claimed_any, claimed.next_in));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn public(text: &str) -> bool {
        is_public(text.parse().unwrap())
    }

    #[test]
    fn special_ipv4_ranges_are_not_public() {
        for ip in [
            "0.0.0.0",
            "0.1.2.3",
            "10.0.0.1",
            "10.255.255.255",
            "100.64.0.1",
            "100.127.255.254",
            "127.0.0.1",
            "127.8.8.8",
            "169.254.169.254",
            "172.16.0.1",
            "172.31.255.255",
            "192.0.0.8",
            "192.0.2.1",
            "192.88.99.1",
            "192.168.1.1",
            "198.18.0.1",
            "198.19.255.255",
            "198.51.100.4",
            "203.0.113.7",
            "224.0.0.1",
            "239.255.255.250",
            "240.0.0.1",
            "255.255.255.255",
        ] {
            assert!(!public(ip), "{ip} must not be probed");
        }
    }

    #[test]
    fn special_ipv6_ranges_are_not_public() {
        for ip in [
            "::",
            "::1",
            "::10.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
            "::ffff:100.64.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a00:1",
            "64:ff9b::7f00:1",
            "64:ff9b:1::1",
            "100::1",
            "2001::1",
            "2001:2::1",
            "2001:db8::1",
            "2001:db8:ffff::1",
            "2002:a00:1::1",
            "2002:c0a8:101::1",
            "3fff::1",
            "3fff:fff::1",
            "5f00::1",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "febf::1",
            "fec0::1",
            "ff02::1",
            "ff0e::1",
        ] {
            assert!(!public(ip), "{ip} must not be probed");
        }
    }

    #[test]
    fn internet_addresses_are_public() {
        for ip in [
            "1.1.1.1",
            "8.8.8.8",
            "100.63.255.255",
            "100.128.0.1",
            "172.15.255.255",
            "172.32.0.1",
            "192.0.1.1",
            "192.169.0.1",
            "198.17.255.255",
            "198.20.0.1",
            "203.0.114.1",
            "223.255.255.254",
            "::ffff:8.8.8.8",
            "64:ff9b::808:808",
            "2002:808:808::1",
            "2001:4860:4860::8888",
            "2606:4700:4700::1111",
            "2a00:1450:4001::1",
            "3fff:1000::1",
        ] {
            assert!(public(ip), "{ip} is on the internet");
        }
    }

    #[test]
    fn the_next_round_waits_for_the_next_lease() {
        let seconds = Duration::from_secs;
        assert_eq!(next_wait(false, None), None, "no live lease");
        assert_eq!(next_wait(true, None), Some(seconds(50)));
        assert_eq!(next_wait(false, Some(seconds(3))), Some(TICK));
        assert_eq!(next_wait(true, Some(seconds(20))), Some(seconds(20)));
        assert_eq!(next_wait(false, Some(seconds(40))), Some(seconds(40)));
    }

    #[test]
    fn server_keys_are_64_hex_digits() {
        let key = parse_key(&"aB".repeat(32)).unwrap();
        assert_eq!(key, [0xab; 32]);
        for bad in [
            "",
            "ab",
            &"ab".repeat(31),
            &"ab".repeat(33),
            &"zz".repeat(32),
            &format!("{}é", "a".repeat(62)),
        ] {
            assert_eq!(parse_key(bad), None, "{bad}");
        }
    }

    #[tokio::test]
    async fn private_addresses_are_never_contacted() {
        // A server on loopback that would answer right: the filter stops the probe first.
        let endpoints = Endpoints::default();
        let fake = quic::tests::Fake::start(quic::tests::Answer::Line(b"SERVER 1 e30\n")).await;
        assert_eq!(
            probe(&endpoints, fake.address, Some(fake.key)).await,
            Err(PRIVATE)
        );
        assert_eq!(fake.connections(), 0, "never contacted");
        for address in ["[::1]:46060", "[::ffff:127.0.0.1]:46060", "10.1.2.3:46060"] {
            assert_eq!(
                probe(&endpoints, address.parse().unwrap(), Some([0; 32])).await,
                Err(PRIVATE)
            );
        }
        // A relayed lease waiting for its relay is not contacted.
        assert_eq!(
            probe(
                &endpoints,
                SocketAddr::new(UNPLACED.parse().unwrap(), 46060),
                Some([0; 32])
            )
            .await,
            Err(WAITING_FOR_RELAY)
        );
        // A protocol 17 lease without a key (never stored) is not contacted either.
        assert_eq!(
            probe(&endpoints, "8.8.8.8:46060".parse().unwrap(), None).await,
            Err(NO_KEY)
        );
    }
}
