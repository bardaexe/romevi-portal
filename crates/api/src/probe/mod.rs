//! Whether players can reach a server. The public list shows a server only when the portal itself
//! got through to it from the internet, so players never see a server they cannot join.
//!
//! **The probe.** Session protocol 17 servers speak QUIC on one UDP port ([`quic`]): the portal
//! connects to the lease's address and port with the server key the server reported
//! (`POST /game/session`) pinned, opens a stream, sends `PUBLIC 1`, and reads the first line back:
//! a ROME VI server answers `SERVER 1 <base64 JSON>` (what launchers read before joining). A
//! server that shows another key is `identity mismatch`. So a listed server is one whose UDP port
//! is open to the internet and whose key is the one the portal hands to players. Older servers
//! (protocol 16 and before) get the same exchange over TCP ([`tcp`]). Connecting and answering
//! each get five seconds; no more than a few KB are read.
//!
//! **When.** Right after a session starts (so a new server shows within seconds), then about once
//! a minute while the lease lives. Every API instance runs the loop: each claims the leases that
//! are due with one `UPDATE … RETURNING` (`FOR UPDATE SKIP LOCKED`), so a lease is probed by one
//! instance at a time. At most [`IN_FLIGHT`] probes run at once per instance.
//!
//! **Never inside.** The address is where the game server's request came from, but it is checked
//! before connecting: private, loopback, link-local, shared (CGNAT), multicast, unspecified,
//! documentation and other special-purpose addresses, IPv4 or IPv6, are never probed. They count
//! as not reachable (`private address`), and the portal cannot be made to reach into a private
//! network.

pub mod quic;
// Protocol 16 and before. To drop them, delete `tcp.rs`, this line and the marked lines in
// `speaks_tcp` and `probe` below.
pub mod tcp;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use sqlx::PgPool;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use uuid::Uuid;

use crate::state::AppState;

pub use quic::Endpoints;

/// The connect timeout, and separately the timeout for the answer.
pub const TIMEOUT: Duration = Duration::from_secs(5);
/// Probes in flight at once, per instance.
pub const IN_FLIGHT: usize = 32;
/// How often the loop looks for leases that are due.
const TICK: Duration = Duration::from_secs(10);
/// The most bytes read from a server.
const ANSWER_LIMIT: usize = 4096;
const REQUEST: &[u8] = b"PUBLIC 1\n";
const ANSWER: &[u8] = b"SERVER 1 ";
/// The first session protocol on QUIC, with a server key.
pub const QUIC_PROTOCOL: u32 = 17;

/// The SQL condition (on the lease `l`) under which a server is online for players: a live lease
/// whose last successful probe is under three minutes old.
pub const LISTED: &str = "(l.expires_at > now() AND l.reachable_at > now() - interval '3 minutes')";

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

/// The session protocol a lease's `version` names (`"17"`), if it is a number.
pub fn protocol(version: &str) -> Option<u32> {
    version.trim().parse().ok()
}

/// Whether a server of this `version` is reached over TCP and may start a session without a key:
/// protocol 16 and before (and versions that are not a protocol number, as older servers sent).
pub fn speaks_tcp(version: &str) -> bool {
    // Protocol 16 and before: `false` once they are dropped.
    tcp::speaks(version)
}

/// A server key as servers report it: 64 hex digits (either case), as its 32 bytes.
pub fn parse_key(text: &str) -> Option<[u8; 32]> {
    let text = text.trim();
    if text.len() != 64 {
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
        IpAddr::V4(v4) => public_v4(v4),
        IpAddr::V6(v6) => public_v6(v6),
    }
}

fn public_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    let special = a == 0 // 0.0.0.0/8: this network, unspecified
        || a == 10 // 10.0.0.0/8: private
        || (a == 100 && (64..128).contains(&b)) // 100.64.0.0/10: shared (CGNAT)
        || a == 127 // 127.0.0.0/8: loopback
        || (a == 169 && b == 254) // 169.254.0.0/16: link-local
        || (a == 172 && (16..32).contains(&b)) // 172.16.0.0/12: private
        || (a == 192 && b == 0 && c == 0) // 192.0.0.0/24: IETF protocol assignments
        || (a == 192 && b == 0 && c == 2) // 192.0.2.0/24: documentation (TEST-NET-1)
        || (a == 192 && b == 88 && c == 99) // 192.88.99.0/24: 6to4 relay anycast (deprecated)
        || (a == 192 && b == 168) // 192.168.0.0/16: private
        || (a == 198 && (b == 18 || b == 19)) // 198.18.0.0/15: benchmarking
        || (a == 198 && b == 51 && c == 100) // 198.51.100.0/24: documentation (TEST-NET-2)
        || (a == 203 && b == 0 && c == 113) // 203.0.113.0/24: documentation (TEST-NET-3)
        || a >= 224; // 224.0.0.0/4 multicast, 240.0.0.0/4 reserved, 255.255.255.255 broadcast
    !special
}

fn public_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        // ::ffff:0:0/96
        return public_v4(v4);
    }
    let s = ip.segments();
    let low32 = |hi: u16, lo: u16| Ipv4Addr::from((u32::from(hi) << 16) | u32::from(lo));
    if s[0] == 0x64 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0] {
        // 64:ff9b::/96: NAT64, the IPv4 address in the last 32 bits.
        return public_v4(low32(s[6], s[7]));
    }
    if s[0] == 0x2002 {
        // 2002::/16: 6to4, the IPv4 address in the next 32 bits.
        return public_v4(low32(s[1], s[2]));
    }
    // Only global unicast (2000::/3) is on the internet. That leaves out ::, ::1, IPv4-compatible
    // addresses, 64:ff9b:1::/48, 100::/64, 5f00::/16, fc00::/7 (unique local), fe80::/10
    // (link-local), fec0::/10 (site-local) and ff00::/8 (multicast).
    let global = (s[0] & 0xe000) == 0x2000;
    let special = (s[0] == 0x2001 && s[1] < 0x0200) // 2001::/23: IETF protocol assignments
        || (s[0] == 0x2001 && s[1] == 0x0db8) // 2001:db8::/32: documentation
        || (s[0] == 0x3fff && s[1] < 0x1000); // 3fff::/20: documentation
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

/// Probes a server: `Ok` when it answers as a ROME VI server, else the reason. A protocol 17
/// server (`version`) is reached over QUIC with `key` pinned; older ones over TCP. Private and
/// other special-purpose addresses are never contacted.
pub async fn probe(
    endpoints: &Endpoints,
    address: SocketAddr,
    version: &str,
    key: Option<[u8; 32]>,
) -> Result<(), &'static str> {
    let address = SocketAddr::new(address.ip().to_canonical(), address.port());
    if !is_public(address.ip()) {
        return Err(PRIVATE);
    }
    // Protocol 16 and before: drop these two lines with them.
    if speaks_tcp(version) {
        return tcp::exchange(address, TIMEOUT).await;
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
    writer.write_all(REQUEST).await.map_err(|e| io_reason(&e))?;
    writer.flush().await.map_err(|e| io_reason(&e))?;
    let mut answer = Vec::with_capacity(256);
    let mut chunk = [0u8; 1024];
    loop {
        let room = (ANSWER_LIMIT - answer.len()).min(chunk.len());
        let read = reader
            .read(&mut chunk[..room])
            .await
            .map_err(|e| io_reason(&e))?;
        if read == 0 {
            return Err(if answer.is_empty() {
                CLOSED
            } else {
                NOT_ROMEVI
            });
        }
        answer.extend_from_slice(&chunk[..read]);
        let line_end = answer.iter().position(|&b| b == b'\n');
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

/// Claims up to `limit` live leases not probed in the last 50 seconds (never probed first), and
/// marks them probed now. Atomic: concurrent claims, from any instance, never return the same
/// lease.
pub async fn claim(db: &PgPool, limit: i64) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as::<_, Due>(
        "UPDATE server_leases SET probed_at = now() WHERE server_id IN ( \
             SELECT server_id FROM server_leases \
             WHERE expires_at > now() AND (probed_at IS NULL OR probed_at < now() - interval '50 seconds') \
             ORDER BY probed_at NULLS FIRST LIMIT $1 FOR UPDATE SKIP LOCKED) \
         RETURNING server_id, host(address) AS address, port, version, transport_key",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Stores a probe's result on the lease, if it still has the address, port and key probed.
/// Answers whether the server just became listed (it was not reachable before).
pub async fn record(db: &PgPool, due: &Due, result: Result<(), &str>) -> sqlx::Result<bool> {
    let was: Option<bool> = sqlx::query_scalar(
        "UPDATE server_leases l SET probe_error = $4, \
             reachable_at = CASE WHEN $4::text IS NULL THEN now() ELSE l.reachable_at END \
         FROM server_leases o \
         WHERE o.server_id = l.server_id AND l.server_id = $1 AND l.address = $2::inet AND l.port = $3 \
             AND l.transport_key IS NOT DISTINCT FROM $5 \
         RETURNING coalesce(o.reachable_at > now() - interval '3 minutes', false)",
    )
    .bind(due.server_id)
    .bind(&due.address)
    .bind(due.port)
    .bind(result.err())
    .bind(due.transport_key.as_deref())
    .fetch_optional(db)
    .await?;
    Ok(result.is_ok() && was == Some(false))
}

/// Probes one lease and stores the result. Waits for a free slot first.
pub async fn check(state: AppState, due: Due) {
    let Ok(_slot) = state.probes.acquire().await else {
        return;
    };
    let key = due
        .transport_key
        .as_deref()
        .and_then(|k| <[u8; 32]>::try_from(k).ok());
    let result = match (due.address.parse::<IpAddr>(), u16::try_from(due.port)) {
        (Ok(ip), Ok(port)) => {
            probe(&state.quic, SocketAddr::new(ip, port), &due.version, key).await
        }
        _ => Err(PRIVATE),
    };
    match record(&state.db, &due, result).await {
        // Listed now: show it at once on this instance; the others' copies are 5 s old at most.
        Ok(true) => state.server_list.invalidate().await,
        Ok(false) => {}
        Err(error) => {
            tracing::warn!(%error, server_id = %due.server_id, "could not store a probe's result")
        }
    }
}

/// Probes every live lease about once a minute, in batches of [`IN_FLIGHT`].
pub async fn run(state: AppState) {
    let mut tick = tokio::time::interval(TICK);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        tick.tick().await;
        loop {
            let due = match claim(&state.db, IN_FLIGHT as i64).await {
                Ok(due) => due,
                Err(error) => {
                    tracing::warn!(%error, "could not claim servers to probe");
                    break;
                }
            };
            let full = due.len() >= IN_FLIGHT;
            futures::future::join_all(due.into_iter().map(|due| check(state.clone(), due))).await;
            if !full {
                break;
            }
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
    fn protocol_17_and_later_speak_quic() {
        for version in ["17", " 17 ", "18", "100"] {
            assert!(!speaks_tcp(version), "{version}");
        }
        for version in ["16", "1", "", "1.0.0", "seventeen"] {
            assert!(speaks_tcp(version), "{version}");
        }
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
            probe(&endpoints, fake.address, "17", Some(fake.key)).await,
            Err(PRIVATE)
        );
        assert_eq!(fake.connections(), 0, "never contacted");
        for address in ["[::1]:46060", "[::ffff:127.0.0.1]:46060", "10.1.2.3:46060"] {
            for version in ["16", "17"] {
                assert_eq!(
                    probe(&endpoints, address.parse().unwrap(), version, Some([0; 32])).await,
                    Err(PRIVATE)
                );
            }
        }
        // A protocol 17 lease without a key (never stored) is not contacted either.
        assert_eq!(
            probe(&endpoints, "8.8.8.8:46060".parse().unwrap(), "17", None).await,
            Err(NO_KEY)
        );
    }
}
