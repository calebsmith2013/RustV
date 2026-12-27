// SPDX-License-Identifier: GPL-3.0-only
//! Stream ownership for the RustV HTTP/1 client. Only return a socket to
//! the pool after consuming exactly one complete, reusable response.
use super::requests::{rv__BodyStep as BodyStep, rv__BodyState as BodyState, rv__response_chunk};
use super::requests::{rv__Exchange as Exchange, rv__initial_response};
use rustv_std::{budget::{now, Instant}, RvAction};
use super::{policy, rv__Wire as Wire, CLOSED, TIMEOUT};
use crate::http_stream as codec;
use rustls::pki_types::ServerName;
use std::{
    collections::VecDeque,
    future::poll_fn,
    sync::{Arc, Mutex, OnceLock},
    task::Poll,
    time::Duration,
};
use crate::task_clock::timeout;
use crate::net::tcp_stream::TcpStream;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

trait Socket: AsyncRead + AsyncWrite + Send + Unpin {}
impl<S: AsyncRead + AsyncWrite + Send + Unpin> Socket for S {}
type Connection = Box<dyn Socket>;

#[derive(Clone, PartialEq)]
struct Peer {
    tls: bool,
    host: String,
    port: u16,
}

fn connector() -> Result<Arc<rustls::ClientConfig>, String> {
    static CLIENT: OnceLock<Result<Arc<rustls::ClientConfig>, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            // Select the same platform trust policy on full and portable hosts.
            let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
            let verifier = rustls_platform_verifier::Verifier::new(provider.clone())
                .map_err(|e| e.to_string())?;
            let mut config = rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .map_err(|e| e.to_string())?
                .dangerous()
                .with_custom_certificate_verifier(Arc::new(verifier))
                .with_no_client_auth();
            config.alpn_protocols = vec![b"http/1.1".to_vec()];
            Ok(Arc::new(config))
        })
        .clone()
}

impl Peer {
    async fn connect(&self) -> Result<Connection, String> {
        let host = self
            .host
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(&self.host);
        let socket = TcpStream::connect((host, self.port))
            .await
            .map_err(|e| e.to_string())?;
        let _ = socket.set_nodelay(true);
        if !self.tls {
            return Ok(Box::new(socket));
        }
        let name = ServerName::try_from(host.to_owned()).map_err(|_| "invalid TLS server name")?;
        let connector = rustv_std::worker(connector).await?;
        let stream = crate::tls_client::connect(connector, name, socket)
            .await
            .map_err(|e| e.to_string())?;
        Ok(Box::new(stream))
    }
}

struct Idle {
    peer: Peer,
    since: Instant,
    socket: Connection,
}

#[derive(Clone)]
pub(super) struct Pool {
    idle: Arc<Mutex<VecDeque<Idle>>>,
    limit: u64,
}

impl Pool {
    pub(super) fn new(limit: Option<u64>) -> Self {
        Self {
            idle: Arc::default(),
            limit: policy::rv__idle_capacity(limit),
        }
    }

    pub(super) fn shared() -> Self {
        static POOL: OnceLock<Pool> = OnceLock::new();
        POOL.get_or_init(|| Self::new(None)).clone()
    }

    fn take(&self, peer: &Peer) -> Option<Connection> {
        let mut idle = self.idle.lock().ok()?;
        let now = now();
        let (expired, slot) = policy::rv__idle_slot(
            idle.len() as u64,
            |i| now.saturating_duration_since(idle[i as usize].since).as_secs(),
            |i| idle[i as usize].peer == *peer,
        );
        idle.drain(..expired as usize);
        Some(idle.remove(slot? as usize)?.socket)
    }

    fn put(&self, peer: Peer, socket: Connection) {
        let Ok(mut idle) = self.idle.lock() else {
            return;
        };
        let Some(remove) = policy::rv__idle_evict(idle.len() as u64, self.limit) else {
            return;
        };
        idle.drain(..remove as usize);
        idle.push_back(Idle {
            peer,
            socket,
            since: now(),
        });
    }

    // Poll each candidate once outside the lock. Only Pending means
    // there is no leftover input, close or error from the last request.
    async fn reuse(&self, peer: &Peer) -> Option<Connection> {
        poll_fn(|cx| {
            let mut candidate = None;
            let quiet = policy::rv__idle_probe(|| {
                candidate = self.take(peer);
                let socket = candidate.as_mut()?;
                let mut byte = [0];
                let mut probe = ReadBuf::new(&mut byte);
                Some(std::pin::Pin::new(socket).poll_read(cx, &mut probe).is_pending())
            });
            Poll::Ready(if quiet { candidate } else { None })
        }).await
    }
}

pub(super) struct Incoming {
    pub(super) head: codec::ResponseHead,
    pub(super) length: Option<u64>,
    pool: Pool,
    peer: Peer,
    socket: Option<Connection>,
    parser: codec::Receiver,
    pending: Arc<[u8]>,
}

async fn read(socket: &mut Connection) -> Result<Arc<[u8]>, String> {
    let mut block = [0; 16384];
    let n = crate::http_listener::read_block(socket, &mut block).await.map_err(|e| e.to_string())?;
    Ok(Arc::from(&block[..n]))
}

async fn send(socket: &mut Connection, wire: &Wire) -> std::io::Result<()> {
    crate::http_listener::write_request(socket, &wire.p_head, &wire.p_body).await
}

// The RustV client chooses when an idle request may be replayed.
// Keep the socket in the exchange so later reads cannot reconnect.
struct Transport<'a> {
    peer: &'a Peer,
    wire: &'a Wire,
    socket: Option<Connection>,
}

impl RvAction<(Exchange,), Result<Arc<[u8]>, (String, bool)>> for Transport<'_> {
    async fn rv_invoke(&mut self, (step,): (Exchange,)) -> Result<Arc<[u8]>, (String, bool)> {
        if step == Exchange::v_Connect {
            self.socket = None;
            self.socket = Some(
                timeout(Duration::from_secs(15), self.peer.connect())
                    .await
                    .map_err(|_| (TIMEOUT.to_owned(), true))?
                    .map_err(|e| (e, true))?,
            );
        }
        let socket = self.socket.as_mut().ok_or_else(|| (CLOSED.to_owned(), false))?;
        if step != Exchange::v_Read {
            send(socket, self.wire).await.map_err(|e| (e.to_string(), false))?;
        }
        read(socket).await.map_err(|e| (e, false))
    }
}

struct Headers {
    method: String,
    partial: Option<codec::Receiver>,
}

type Decoded = (codec::Receiver, codec::ResponseHead, Arc<[u8]>, Option<u64>);

impl RvAction<(Arc<[u8]>,), Result<Option<Decoded>, String>> for Headers {
    async fn rv_invoke(&mut self, (data,): (Arc<[u8]>,)) -> Result<Option<Decoded>, String> {
        let parser = match self.partial.take() {
            Some(parser) => parser,
            None => codec::rv_receiver(std::mem::take(&mut self.method), u64::MAX).await?,
        };
        let (parser, rest, length) = codec::rv__client_head(parser, data).await?;
        if let Some(head) = parser.p_head.clone() {
            return Ok(Some((parser, head, rest, length)));
        }
        self.partial = Some(parser);
        Ok(None)
    }
}

// A live cursor can have a zero-byte budget while it awaits trailers.
type Chunk = (Arc<[u8]>, Option<u64>);

impl Incoming {
    // A connect failure is eligible for a bounded retry. A malformed
    // response is not. Never include a request target or headers in errors.
    pub(super) async fn start(pool: Pool, wire: Wire) -> Result<Self, (String, bool)> {
        let peer = Peer {
            tls: wire.p_secure,
            host: wire.p_hostname.clone(),
            port: u16::try_from(wire.p_port).map_err(|_| ("invalid HTTP port".into(), false))?,
        };
        let socket = pool.reuse(&peer).await;
        let pooled = socket.is_some();
        let mut transport = Transport { peer: &peer, wire: &wire, socket };
        let headers = Headers { method: wire.p_method.clone(), partial: None };
        let (parser, head, pending, length) = rv__initial_response(
            wire.p_method.clone(), wire.p_body.is_empty(), pooled, &mut transport, headers,
        ).await?;
        let socket = transport.socket;
        let mut response = Self { head, length, pool, peer, socket, parser, pending };
        response.finish();
        Ok(response)
    }

    fn finish(&mut self) {
        if !self.parser.p_complete {
            return;
        }
        let Some(socket) = self.socket.take() else {
            return;
        };
        if self.parser.p_reusable && self.pending.is_empty() {
            self.pool.put(self.peer.clone(), socket);
        }
    }

    pub(super) fn complete(&self) -> bool {
        self.parser.p_complete
    }

    pub(super) async fn chunk(&mut self, remaining: u64) -> Result<Option<Chunk>, String> {
        let (data, length) = rv__response_chunk(
            self.length, remaining, self.socket.is_some(), !self.pending.is_empty(), &mut *self,
        ).await?;
        self.length = length;
        Ok(data)
    }
}

impl RvAction<(BodyStep,), Result<BodyState, String>> for Incoming {
    async fn rv_invoke(&mut self, (step,): (BodyStep,)) -> Result<BodyState, String> {
        let data = match step {
            BodyStep::v_Read => {
                self.pending = read(self.socket.as_mut().ok_or(CLOSED)?).await?;
                None
            }
            BodyStep::v_Decode => {
                // Retain both inputs if the caller drops the future while
                // decoding. Replace the checkpoint only on success.
                let next = codec::rv__client_body(self.parser.clone(), self.pending.clone()).await?;
                self.parser = next.p_state;
                self.pending = next.p_rest;
                self.finish();
                Some(next.p_data)
            }
            BodyStep::v_Finish => {
                self.parser = codec::rv_end_response(self.parser.clone()).await?;
                self.finish();
                None
            }
        };
        Ok(BodyState {
            p_active: self.socket.is_some(),
            p_buffered: !self.pending.is_empty(),
            p_data: data,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::socket_pair::{duplex, TestRead, TestWrite};

    #[test]
    fn cancelled_read_preserves_a_split_chunk_header() {
        use std::future::Future;
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
            timeout(Duration::from_secs(5), async {
                let peer = Peer { host: "local".into(), tls: false, port: 80 };
                let request = b"GET / HTTP/1.1\r\nHost: local\r\n\r\n";
                let wire = Wire {
                    p_method: "GET".into(),
                    p_hostname: peer.host.clone(),
                    p_port: peer.port.into(),
                    p_secure: false,
                    p_head: Arc::from(&request[..]),
                    p_body: Arc::from([]),
                };
                let (socket, mut remote) = duplex(512);
                let pool = Pool::new(Some(1));
                pool.put(peer.clone(), Box::new(socket));
                let opened = tokio::spawn(Incoming::start(pool.clone(), wire));
                let mut sent = vec![0; request.len()];
                remote.read_exact(&mut sent).await.unwrap();
                assert_eq!(sent, request);
                remote.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r").await.unwrap();
                let mut response = opened.await.unwrap().unwrap();
                {
                    let mut pending = Box::pin(response.chunk(3));
                    poll_fn(|cx| {
                        assert!(pending.as_mut().poll(cx).is_pending());
                        Poll::Ready(())
                    }).await;
                }
                assert!(pool.take(&peer).is_none());
                remote.write_all(b"\nabc\r\n").await.unwrap();
                let (data, remaining) = response.chunk(3).await.unwrap().unwrap();
                assert_eq!(&*data, b"abc");
                assert_eq!(remaining, Some(0));
                assert!(pool.take(&peer).is_none());
                remote.write_all(b"0\r\n\r\n").await.unwrap();
                assert!(response.chunk(0).await.unwrap().is_none());
                assert!(response.complete());
                assert!(pool.take(&peer).is_some());
            }).await.unwrap()
        });
    }

    // Drop a peer after it has accepted the request, so the idle probe
    // succeeds and the next operation encounters EOF deterministically.
    #[test]
    fn only_a_stale_bodyless_read_can_reconnect_before_response_bytes() {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            timeout(Duration::from_secs(10), async {
                for (method, body, partial, replay) in [
                    ("GET", "", false, true),
                    ("HEAD", "", false, true),
                    ("POST", "", false, false),
                    ("GET", "x", false, false),
                    ("GET", "", true, false),
                ] {
                    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let port = listener.local_addr().unwrap().port();
                    let peer = Peer { host: "127.0.0.1".into(), tls: false, port };
                    let head = format!(
                        "{method} / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n\r\n",
                        body.len(),
                    );
                    let request = format!("{head}{body}");
                    let wire = Wire {
                        p_method: method.into(),
                        p_hostname: peer.host.clone(),
                        p_secure: false,
                        p_port: port.into(),
                        p_head: Arc::from(head.as_bytes()),
                        p_body: Arc::from(body.as_bytes()),
                    };
                    let (socket, mut remote) = duplex(1024);
                    let pool = Pool::new(Some(1));
                    pool.put(peer, Box::new(socket));
                    let response = tokio::spawn(Incoming::start(pool, wire));
                    let mut sent = vec![0; request.len()];
                    remote.read_exact(&mut sent).await.unwrap();
                    assert_eq!(sent, request.as_bytes());
                    if partial {
                        remote.write_all(b"HTTP/1.").await.unwrap();
                    }
                    drop(remote);
                    if replay {
                        let (mut server, _) = listener.accept().await.unwrap();
                        server.read_exact(&mut sent).await.unwrap();
                        assert_eq!(sent, request.as_bytes());
                        server.write_all(b"HTTP/1.1 204 No Content\r\n\r\n").await.unwrap();
                        let reply = response.await.unwrap().unwrap();
                        assert_eq!(reply.head.p_status, 204);
                        assert!(reply.complete());
                    } else {
                        let Err(issue) = response.await.unwrap() else { panic!("unexpected replay") };
                        assert_eq!(issue, (CLOSED.to_owned(), false));
                    }
                }
            }).await.unwrap()
        });
    }

    #[test]
    fn reuse_skips_readable_and_closed_sockets_without_mixing_peers() {
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
            timeout(Duration::from_secs(5), async {
                let peer = Peer { host: "local".into(), tls: false, port: 80 };
                let secure = Peer { tls: true, ..peer.clone() };
                let pool = Pool::new(Some(5));
                let (first, mut oldest) = duplex(8);
                let (next, mut latest) = duplex(8);
                let (other, mut protected) = duplex(8);
                let (dirty, mut sender) = duplex(8);
                let (closed, remote) = duplex(8);
                pool.put(peer.clone(), Box::new(first));
                pool.put(peer.clone(), Box::new(next));
                pool.put(secure.clone(), Box::new(other));
                pool.put(peer.clone(), Box::new(dirty));
                pool.put(peer.clone(), Box::new(closed));
                sender.write_all(b"stale").await.unwrap();
                drop(remote);

                pool.reuse(&peer).await.unwrap().write_all(b"a").await.unwrap();
                assert_eq!(latest.read_u8().await.unwrap(), b'a');
                assert_eq!(sender.read(&mut [0]).await.unwrap(), 0);
                pool.reuse(&peer).await.unwrap().write_all(b"b").await.unwrap();
                assert_eq!(oldest.read_u8().await.unwrap(), b'b');
                assert!(pool.reuse(&peer).await.is_none());
                pool.reuse(&secure).await.unwrap().write_all(b"c").await.unwrap();
                assert_eq!(protected.read_u8().await.unwrap(), b'c');
            }).await.unwrap()
        });
    }

    #[test]
    fn idle_sockets_expire_at_ninety_seconds_on_the_runtime_clock() {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(async {
                let pool = Pool::new(Some(2));
                let peer = Peer { host: "local".into(), tls: false, port: 80 };
                for _ in 0..2 {
                    pool.put(peer.clone(), Box::new(duplex(8).0));
                }
                tokio::time::advance(Duration::from_millis(89_999)).await;
                assert!(pool.take(&peer).is_some());
                tokio::time::advance(Duration::from_millis(1)).await;
                assert!(pool.take(&peer).is_none());
            });
    }

    #[test]
    fn bounded_pool_drops_the_oldest_before_returning_a_socket() {
        let peer = Peer { host: "local".into(), tls: false, port: 80 };
        let mut other = peer.clone();
        other.port = 81;
        let pool = Pool::new(Some(1));
        pool.put(peer.clone(), Box::new(duplex(8).0));
        pool.put(other.clone(), Box::new(duplex(8).0));
        assert!(pool.take(&peer).is_none());
        assert!(pool.take(&other).is_some());
        let disabled = Pool::new(Some(0));
        disabled.put(peer.clone(), Box::new(duplex(8).0));
        assert!(disabled.take(&peer).is_none());
    }
}
