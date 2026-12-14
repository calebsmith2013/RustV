// SPDX-License-Identifier: GPL-3.0-only
//! The client and server use the same bounded frame decoder and independent
//! read and write halves. Control frames stay inside the protocol library.
use super::{deadline, error, Listener, Shared};
use futures_util::{
    stream::{SplitSink, SplitStream},
    SinkExt, StreamExt,
};
use std::sync::Arc;
use tokio::{net::TcpStream, sync::Mutex};
use tokio_tungstenite::{
    accept_async_with_config, client_async_tls_with_config,
    tungstenite::{protocol::WebSocketConfig, Message as Frame},
    Connector, MaybeTlsStream, WebSocketStream,
};

type Stream = WebSocketStream<MaybeTlsStream<TcpStream>>;

const MAX_MESSAGE: usize = 4 * 1024 * 1024;

fn config() -> WebSocketConfig {
    WebSocketConfig::default()
        .read_buffer_size(16 * 1024)
        .write_buffer_size(16 * 1024)
        .max_write_buffer_size(2 * MAX_MESSAGE)
        .max_message_size(Some(MAX_MESSAGE))
        .max_frame_size(Some(MAX_MESSAGE))
}

struct Duplex {
    input: Mutex<SplitStream<Stream>>,
    output: Mutex<SplitSink<Stream, Frame>>,
}

#[derive(Clone)]
pub struct WebSocket(Shared<Duplex>);

impl WebSocket {
    fn new(socket: Stream) -> Self {
        let (output, input) = socket.split();
        Self(Shared::new(Duplex {
            input: Mutex::new(input),
            output: Mutex::new(output),
        }))
    }

    async fn send(&self, frame: Frame, milliseconds: u64) -> Result<(), String> {
        if frame.len() > MAX_MESSAGE {
            return Err("WebSocket message exceeds 4 MiB".into());
        }
        self.0
            .write(milliseconds, |stream| async move {
                stream.output.lock().await.send(frame).await.map_err(error)
            })
            .await
    }
}

fn tls() -> Result<Connector, String> {
    // The full SDK can link multiple rustls providers. Choose one explicitly
    // here without changing the process default for the application's clients.
    let roots = rustls::RootCertStore::from_iter(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let client = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(error)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Connector::Rustls(Arc::new(client)))
}

pub async fn rv_ws_connect(address: String, milliseconds: u64) -> Result<WebSocket, String> {
    let url = url::Url::parse(&address).map_err(error)?;
    if !matches!(url.scheme(), "ws" | "wss")
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
    {
        return Err("expected a ws:// or wss:// URL without credentials or a fragment".into());
    }
    let host = url
        .host_str()
        .ok_or("missing WebSocket host")?
        .trim_matches(['[', ']']);
    let port = url
        .port_or_known_default()
        .ok_or("missing WebSocket port")?;
    deadline(milliseconds, async {
        let connector = if url.scheme() == "wss" {
            tls()?
        } else {
            Connector::Plain
        };
        let tcp = TcpStream::connect((host, port)).await.map_err(error)?;
        let (socket, _) =
            client_async_tls_with_config(url.as_str(), tcp, Some(config()), Some(connector))
                .await
                .map_err(error)?;
        Ok(WebSocket::new(socket))
    })
    .await
}

pub async fn rv_ws_accept(
    listener: Listener,
    milliseconds: u64,
) -> Result<Option<WebSocket>, String> {
    listener
        .inner
        .wait(milliseconds, |inner| async move {
            let (tcp, _) = inner.accept().await.map_err(error)?;
            let stream = accept_async_with_config(MaybeTlsStream::Plain(tcp), Some(config()))
                .await
                .map_err(error)?;
            Ok(WebSocket::new(stream))
        })
        .await
}

pub async fn rv_ws_text(socket: WebSocket, text: String, milliseconds: u64) -> Result<(), String> {
    socket.send(Frame::Text(text.into()), milliseconds).await
}

pub async fn rv_ws_binary(
    socket: WebSocket,
    data: Arc<[u8]>,
    milliseconds: u64,
) -> Result<(), String> {
    if data.len() > MAX_MESSAGE {
        return Err("WebSocket message exceeds 4 MiB".into());
    }
    socket
        .send(Frame::binary(data.to_vec()), milliseconds)
        .await
}

#[derive(Clone)]
pub struct Message {
    pub p_kind: String,
    pub p_text: String,
    pub p_data: Arc<[u8]>,
    pub p_code: u64,
}

pub async fn rv_ws_receive(
    socket: WebSocket,
    milliseconds: u64,
) -> Result<Option<Message>, String> {
    let result = socket
        .0
        .wait(milliseconds, |stream| async move {
            let mut input = stream.input.lock().await;
            let mut message = Message {
                p_kind: "close".into(),
                p_text: String::new(),
                p_data: Arc::from([]),
                p_code: 0,
            };
            while let Some(frame) = input.next().await {
                match frame.map_err(error)? {
                    Frame::Text(text) => {
                        message.p_kind = "text".into();
                        message.p_text = text.to_string();
                    }
                    Frame::Binary(bytes) => {
                        message.p_kind = "binary".into();
                        message.p_data = Arc::from(bytes.as_ref());
                    }
                    Frame::Close(reason) => {
                        if let Some(reason) = reason {
                            message.p_code = u16::from(reason.code).into();
                            message.p_text = reason.reason.to_string();
                        }
                        // Send the close acknowledgement queued by tungstenite.
                        let _ = stream.output.lock().await.flush().await;
                    }
                    Frame::Ping(_) | Frame::Pong(_) | Frame::Frame(_) => continue,
                }
                break;
            }
            Ok(message)
        })
        .await;
    if result.is_err() || matches!(result, Ok(Some(ref message)) if message.p_kind == "close") {
        socket.0.close();
    }
    result
}

pub async fn rv_ws_close(socket: WebSocket, milliseconds: u64) -> Result<(), String> {
    let result = socket.send(Frame::Close(None), milliseconds).await;
    socket.0.close();
    result
}
