// SPDX-License-Identifier: GPL-3.0-only
//! Native, asynchronous networking. Handles share their lifetime, including
//! explicit close, and never hold a standard mutex across a suspension.
use rustv_std::RvList;
use std::{collections::HashSet, future::Future, net::SocketAddr, sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{lookup_host, tcp, TcpListener, TcpStream, UdpSocket},
    sync::{watch, Mutex},
    time::timeout,
};

#[path = "net_websocket.rs"]
mod websocket;
pub use websocket::*;

fn error(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn address(text: &str) -> Result<SocketAddr, String> {
    text.parse()
        .map_err(|_| "expected an IP address and port, such as 127.0.0.1:0".into())
}

async fn deadline<T>(
    ms: u64,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    timeout(Duration::from_millis(ms), future)
        .await
        .map_err(|_| "network operation timed out".to_string())?
}

// The watch channel holds the only long-lived socket reference. Closing it
// drops the socket even if a program keeps copies of a handle in scope.
struct Shared<T>(watch::Sender<Option<Arc<T>>>);

impl<T> Clone for Shared<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> Shared<T> {
    fn new(socket: T) -> Self {
        Self(watch::channel(Some(Arc::new(socket))).0)
    }

    fn close(&self) {
        self.0.send_replace(None);
    }

    async fn wait<R, F: Future<Output = Result<R, String>>>(
        &self,
        ms: u64,
        operation: impl FnOnce(Arc<T>) -> F,
    ) -> Result<Option<R>, String> {
        let mut state = self.0.subscribe();
        let socket = state.borrow_and_update().clone().ok_or("socket closed")?;
        tokio::select! {
            biased;
            _ = state.changed() => Err("socket closed".into()),
            result = timeout(Duration::from_millis(ms), operation(socket)) => {
                result.map(|item| item.map(Some)).unwrap_or(Ok(None))
            },
        }
    }

    // A timed-out write may have transmitted only part of a frame. Prevent
    // callers from appending another message to that incomplete stream.
    async fn write<F: Future<Output = Result<(), String>>>(
        &self,
        ms: u64,
        operation: impl FnOnce(Arc<T>) -> F,
    ) -> Result<(), String> {
        match self.wait(ms, operation).await {
            Ok(Some(())) => Ok(()),
            failure => {
                self.close();
                Err(failure
                    .err()
                    .unwrap_or_else(|| "network write timed out".into()))
            }
        }
    }
}

pub async fn rv_resolve(
    host: String,
    port: u64,
    milliseconds: u64,
) -> Result<RvList<String>, String> {
    let port = u16::try_from(port).map_err(|_| "port must be in 0..=65535")?;
    deadline(milliseconds, async {
        let mut seen = HashSet::new();
        let addresses = lookup_host((host.as_str(), port))
            .await
            .map_err(error)?
            .filter(|addr| seen.insert(*addr))
            .map(|addr| addr.to_string())
            .collect();
        Ok(RvList::from_vec(addresses))
    })
    .await
}

#[derive(Clone)]
pub struct Listener {
    pub p_address: String,
    pub p_port: u64,
    inner: Shared<TcpListener>,
}

pub async fn rv_tcp_listen(bind: String) -> Result<Listener, String> {
    let socket = TcpListener::bind(address(&bind)?).await.map_err(error)?;
    let local = socket.local_addr().map_err(error)?;
    Ok(Listener {
        p_address: local.to_string(),
        p_port: u64::from(local.port()),
        inner: Shared::new(socket),
    })
}

pub async fn rv_listener_close(listener: Listener) {
    listener.inner.close();
}

struct Duplex {
    input: Mutex<tcp::OwnedReadHalf>,
    output: Mutex<tcp::OwnedWriteHalf>,
}

#[derive(Clone)]
pub struct Connection {
    pub p_address: String,
    pub p_peer: String,
    inner: Shared<Duplex>,
}

fn connection(socket: TcpStream) -> Result<Connection, String> {
    let local = socket.local_addr().map_err(error)?;
    let peer = socket.peer_addr().map_err(error)?;
    let (input, output) = socket.into_split();
    Ok(Connection {
        p_address: local.to_string(),
        p_peer: peer.to_string(),
        inner: Shared::new(Duplex {
            input: Mutex::new(input),
            output: Mutex::new(output),
        }),
    })
}

pub async fn rv_tcp_connect(address: String, milliseconds: u64) -> Result<Connection, String> {
    deadline(milliseconds, async {
        connection(TcpStream::connect(address).await.map_err(error)?)
    })
    .await
}

pub async fn rv_tcp_accept(
    listener: Listener,
    milliseconds: u64,
) -> Result<Option<Connection>, String> {
    listener
        .inner
        .wait(milliseconds, |socket| async move {
            connection(socket.accept().await.map_err(error)?.0)
        })
        .await
}

pub async fn rv_tcp_read(
    stream: Connection,
    limit: u64,
    milliseconds: u64,
) -> Result<Option<Arc<[u8]>>, String> {
    if !(1..=16 * 1024 * 1024).contains(&limit) {
        return Err("TCP read limit must be between 1 byte and 16 MiB".into());
    }
    stream
        .inner
        .wait(milliseconds, |socket| async move {
            let mut input = socket.input.lock().await;
            let mut buf = vec![0; limit as usize];
            let count = input.read(&mut buf).await.map_err(error)?;
            Ok(Arc::from(&buf[..count]))
        })
        .await
}

pub async fn rv_tcp_write(
    stream: Connection,
    data: Arc<[u8]>,
    milliseconds: u64,
) -> Result<(), String> {
    stream
        .inner
        .write(milliseconds, |socket| async move {
            socket
                .output
                .lock()
                .await
                .write_all(&data)
                .await
                .map_err(error)
        })
        .await
}

pub async fn rv_tcp_finish(stream: Connection, milliseconds: u64) -> Result<(), String> {
    stream
        .inner
        .write(milliseconds, |socket| async move {
            socket.output.lock().await.shutdown().await.map_err(error)
        })
        .await
}

pub async fn rv_tcp_close(stream: Connection) {
    stream.inner.close();
}

#[derive(Clone)]
pub struct DatagramSocket {
    pub p_address: String,
    pub p_port: u64,
    inner: Shared<UdpSocket>,
}

#[derive(Clone)]
pub struct Datagram {
    pub p_peer: String,
    pub p_data: Arc<[u8]>,
}

pub async fn rv_udp_bind(bind: String) -> Result<DatagramSocket, String> {
    let socket = UdpSocket::bind(address(&bind)?).await.map_err(error)?;
    let local = socket.local_addr().map_err(error)?;
    Ok(DatagramSocket {
        p_address: local.to_string(),
        p_port: u64::from(local.port()),
        inner: Shared::new(socket),
    })
}

pub async fn rv_udp_send(
    socket: DatagramSocket,
    peer: String,
    data: Arc<[u8]>,
    milliseconds: u64,
) -> Result<(), String> {
    if data.len() > 65_507 {
        return Err("UDP payload exceeds 65507 bytes".into());
    }
    socket
        .inner
        .wait(milliseconds, |udp| async move {
            let count = udp.send_to(&data, address(&peer)?).await.map_err(error)?;
            if count != data.len() {
                return Err("incomplete UDP datagram".into());
            }
            Ok(())
        })
        .await?
        .ok_or_else(|| "UDP send timed out".into())
}

pub async fn rv_udp_receive(
    socket: DatagramSocket,
    milliseconds: u64,
) -> Result<Option<Datagram>, String> {
    socket
        .inner
        .wait(milliseconds, |udp| async move {
            let mut buffer = vec![0; 65_535];
            let (count, peer) = udp.recv_from(&mut buffer).await.map_err(error)?;
            Ok(Datagram {
                p_peer: peer.to_string(),
                p_data: Arc::from(&buffer[..count]),
            })
        })
        .await
}

pub async fn rv_udp_close(socket: DatagramSocket) {
    socket.inner.close();
}
