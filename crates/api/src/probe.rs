//! Whether players can reach a server. The public list shows a server only when the portal itself
//! got through to it from the internet, so players never see a server they cannot join.
//!
//! **The probe.** Connect over TCP to the lease's address and port, send `PUBLIC 1`, and read the
//! first line back: a ROME VI server answers `SERVER 1 <base64 JSON>` (the launcher's
//! `server_info` in romevi-client, `src-tauri/src/romevi/online.rs`). Connecting and answering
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

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use sqlx::PgPool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use uuid::Uuid;

use crate::state::AppState;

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

/// The SQL condition (on the lease `l`) under which a server is online for players: a live lease
/// whose last successful probe is under three minutes old.
pub const LISTED: &str = "(l.expires_at > now() AND l.reachable_at > now() - interval '3 minutes')";

pub const PRIVATE: &str = "private address";
pub const TIMED_OUT: &str = "timed out";
pub const REFUSED: &str = "refused";
pub const NOT_ROMEVI: &str = "not a ROME VI server";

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

/// Why a connection failed, in a few words.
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

/// Probes a server: `Ok` when it answers as a ROME VI server, else the reason. Private and other
/// special-purpose addresses are never contacted.
pub async fn probe(address: SocketAddr) -> Result<(), &'static str> {
    let address = SocketAddr::new(address.ip().to_canonical(), address.port());
    if !is_public(address.ip()) {
        return Err(PRIVATE);
    }
    exchange(address, TIMEOUT).await
}

/// The exchange itself, with no address check: `PUBLIC 1` out, and the first line back must
/// start with `SERVER 1 `. `timeout` bounds the connect, and separately the answer.
pub async fn exchange(address: SocketAddr, timeout: Duration) -> Result<(), &'static str> {
    let mut stream = match tokio::time::timeout(timeout, TcpStream::connect(address)).await {
        Err(_) => return Err(TIMED_OUT),
        Ok(Err(error)) => return Err(io_reason(&error)),
        Ok(Ok(stream)) => stream,
    };
    let _ = stream.set_nodelay(true);
    tokio::time::timeout(timeout, ask(&mut stream))
        .await
        .unwrap_or(Err(TIMED_OUT))
}

async fn ask(stream: &mut TcpStream) -> Result<(), &'static str> {
    stream.write_all(REQUEST).await.map_err(|e| io_reason(&e))?;
    let mut answer = Vec::with_capacity(256);
    let mut chunk = [0u8; 1024];
    loop {
        let room = (ANSWER_LIMIT - answer.len()).min(chunk.len());
        let read = stream
            .read(&mut chunk[..room])
            .await
            .map_err(|e| io_reason(&e))?;
        if read == 0 {
            return Err(if answer.is_empty() {
                "closed without answering"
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

/// A lease due for a probe: server, address, port.
pub type Due = (Uuid, String, i32);

/// Claims up to `limit` live leases not probed in the last 50 seconds (never probed first), and
/// marks them probed now. Atomic: concurrent claims, from any instance, never return the same
/// lease.
pub async fn claim(db: &PgPool, limit: i64) -> sqlx::Result<Vec<Due>> {
    sqlx::query_as::<_, Due>(
        "UPDATE server_leases SET probed_at = now() WHERE server_id IN ( \
             SELECT server_id FROM server_leases \
             WHERE expires_at > now() AND (probed_at IS NULL OR probed_at < now() - interval '50 seconds') \
             ORDER BY probed_at NULLS FIRST LIMIT $1 FOR UPDATE SKIP LOCKED) \
         RETURNING server_id, host(address), port",
    )
    .bind(limit)
    .fetch_all(db)
    .await
}

/// Stores a probe's result on the lease, if it still has that address and port. Answers whether
/// the server just became listed (it was not reachable before).
pub async fn record(
    db: &PgPool,
    server_id: Uuid,
    address: &str,
    port: i32,
    result: Result<(), &str>,
) -> sqlx::Result<bool> {
    let was: Option<bool> = sqlx::query_scalar(
        "UPDATE server_leases l SET probe_error = $4, \
             reachable_at = CASE WHEN $4::text IS NULL THEN now() ELSE l.reachable_at END \
         FROM server_leases o \
         WHERE o.server_id = l.server_id AND l.server_id = $1 AND l.address = $2::inet AND l.port = $3 \
         RETURNING coalesce(o.reachable_at > now() - interval '3 minutes', false)",
    )
    .bind(server_id)
    .bind(address)
    .bind(port)
    .bind(result.err())
    .fetch_optional(db)
    .await?;
    Ok(result.is_ok() && was == Some(false))
}

/// Probes one lease and stores the result. Waits for a free slot first.
pub async fn check(state: AppState, server_id: Uuid, address: String, port: i32) {
    let Ok(_slot) = state.probes.acquire().await else {
        return;
    };
    let result = match (address.parse::<IpAddr>(), u16::try_from(port)) {
        (Ok(ip), Ok(port)) => probe(SocketAddr::new(ip, port)).await,
        _ => Err(PRIVATE),
    };
    match record(&state.db, server_id, &address, port, result).await {
        // Listed now: show it at once on this instance; the others' copies are 5 s old at most.
        Ok(true) => state.server_list.invalidate().await,
        Ok(false) => {}
        Err(error) => tracing::warn!(%error, %server_id, "could not store a probe's result"),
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
            futures::future::join_all(
                due.into_iter()
                    .map(|(id, address, port)| check(state.clone(), id, address, port)),
            )
            .await;
            if !full {
                break;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::net::TcpListener;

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

    #[tokio::test]
    async fn private_addresses_are_never_contacted() {
        // A listener on loopback that would answer right: the filter stops the probe first.
        let (address, _server) = fake(Some(b"SERVER 1 e30\n")).await;
        assert_eq!(probe(address).await, Err(PRIVATE));
    }

    /// A fake server on loopback: answers `answer` to the first line (None: stays silent).
    async fn fake(answer: Option<&'static [u8]>) -> (SocketAddr, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut line = Vec::new();
                    let mut byte = [0u8; 1];
                    while socket.read(&mut byte).await.unwrap_or(0) == 1 && byte[0] != b'\n' {
                        line.push(byte[0]);
                    }
                    assert_eq!(line, b"PUBLIC 1");
                    match answer {
                        Some(answer) => {
                            let _ = socket.write_all(answer).await;
                        }
                        None => tokio::time::sleep(Duration::from_secs(30)).await,
                    }
                });
            }
        });
        (address, task)
    }

    const SHORT: Duration = Duration::from_millis(500);

    #[tokio::test]
    async fn a_rome_vi_server_is_reachable() {
        let (address, _server) = fake(Some(b"SERVER 1 eyJuYW1lIjoiTGVvbmlkYSJ9\n")).await;
        assert_eq!(exchange(address, SHORT).await, Ok(()));
    }

    #[tokio::test]
    async fn the_answer_may_arrive_in_pieces_and_be_long() {
        let mut long = b"SERVER 1 ".to_vec();
        long.extend(std::iter::repeat_n(b'A', 8000));
        long.push(b'\n');
        let (address, _server) = fake(Some(Box::leak(long.into_boxed_slice()))).await;
        assert_eq!(exchange(address, SHORT).await, Ok(()));
    }

    #[tokio::test]
    async fn another_answer_is_not_a_rome_vi_server() {
        for answer in [
            &b"HTTP/1.1 400 Bad Request\r\n\r\n"[..],
            b"SERVER 2 e30\n",
            b"SERVER 1\n",
            b"ERROR unknown request\n",
            b"server 1 e30\n",
        ] {
            let (address, _server) = fake(Some(answer)).await;
            assert_eq!(
                exchange(address, SHORT).await,
                Err(NOT_ROMEVI),
                "{}",
                String::from_utf8_lossy(answer)
            );
        }
        let (address, _server) = fake(Some(b"")).await;
        assert_eq!(
            exchange(address, SHORT).await,
            Err("closed without answering")
        );
    }

    #[tokio::test]
    async fn a_silent_server_times_out() {
        let (address, _server) = fake(None).await;
        let started = std::time::Instant::now();
        assert_eq!(exchange(address, SHORT).await, Err(TIMED_OUT));
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[tokio::test]
    async fn a_closed_port_is_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        // Windows retries a refused connect for about two seconds before it reports it.
        assert_eq!(exchange(address, TIMEOUT).await, Err(REFUSED));
    }

    #[tokio::test]
    async fn an_endless_answer_is_cut_off() {
        // No newline and not the answer: decided on the first bytes, never read to the end.
        let junk: &'static [u8] = Box::leak(vec![b'x'; 1 << 20].into_boxed_slice());
        let (address, _server) = fake(Some(junk)).await;
        assert_eq!(exchange(address, SHORT).await, Err(NOT_ROMEVI));
    }
}
