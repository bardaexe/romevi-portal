//! The probe of session protocol 16 and older servers: `PUBLIC 1` over TCP, no server key. Only
//! the protocol 16 servers that exist until protocol 17 is out use it; to drop them, delete this
//! file and the lines marked in `probe/mod.rs`.

use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::TcpStream;

use super::{QUIC_PROTOCOL, TIMED_OUT, ask, io_reason, protocol};

/// Protocol 16 and before, and versions that are not a protocol number (older servers).
pub fn speaks(version: &str) -> bool {
    protocol(version).is_none_or(|p| p < QUIC_PROTOCOL)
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
    let (mut reader, mut writer) = stream.split();
    tokio::time::timeout(timeout, ask(&mut reader, &mut writer))
        .await
        .unwrap_or(Err(TIMED_OUT))
}

#[cfg(test)]
mod tests {
    use super::super::{CLOSED, NOT_ROMEVI, REFUSED, TIMEOUT};
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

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
        assert_eq!(exchange(address, SHORT).await, Err(CLOSED));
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
