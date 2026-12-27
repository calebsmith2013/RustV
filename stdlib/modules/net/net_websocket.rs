// SPDX-License-Identifier: GPL-3.0-only
//! Native transport for the RustV WebSocket codec. Keep the read buffer,
//! partial messages, and the write cursor with the shared connection.
use super::{deadline, error, socket_io, Listener, Shared};
use super::protocol::{
    self as session, rv__WsEvent as Step, rv__WsRead as Input, rv__WsWrite as Output,
};
use std::sync::Arc;
use crate::task_gate::Mutex;
use super::TcpStream;
use crate::net::socket_io::{AsyncRead, AsyncWrite};
use socket_io::{ReadHalf, WriteHalf};
use rustls::pki_types::ServerName;

mod codec {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/websocket.rs"));
}
use codec::rustv::{
    self as protocol,
    native::{Buffer, View},
};

trait Transport: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Transport for T {}
type Wire = Box<dyn Transport>;

async fn read_more(
    stream: &mut (impl AsyncRead + Unpin),
    data: &mut Vec<u8>,
) -> Result<(), String> {
    if socket_io::append(stream, data).await.map_err(error)? == 0 {
        return Err("WebSocket connection ended without a close frame".into());
    }
    Ok(())
}

// Preserve bytes after CRLF CRLF. The opening frame may already be in
// the same TCP segment as the upgrade response.
async fn headers(
    stream: &mut (impl AsyncRead + Unpin),
    data: &mut Vec<u8>,
) -> Result<String, String> {
    loop {
        let previous = data.len() as u64;
        read_more(stream, data).await?;
        if let Some(end) = protocol::rv_handshake_end(View::Read(data), previous)? {
            let text = String::from_utf8_lossy(&data[..end as usize]).into_owned();
            data.drain(..end as usize);
            return Ok(text);
        }
    }
}

fn random<const N: usize>() -> Result<Arc<[u8]>, String> {
    let mut bytes = [0; N];
    aws_lc_rs::rand::fill(&mut bytes).map_err(|_| "random source unavailable")?;
    Ok(bytes.into())
}

fn packet(server: bool, kind: u64, data: &[u8]) -> Result<Vec<u8>, String> {
    let size = data.len() as u64;
    let header = protocol::rv_outgoing(server, kind, size, random::<4>)?;
    let mut frame = Vec::with_capacity(header.len() + data.len());
    frame.extend_from_slice(&header);
    frame.extend_from_slice(data);
    protocol::rv_apply_mask(Buffer::new(&mut frame), header.len() as u64, size);
    Ok(frame)
}

struct Writer {
    stream: WriteHalf<Wire>,
    pending: Vec<u8>,
    sent: usize,
    closing: bool,
}

impl Writer {
    // Keep all progress on the socket, including the handoff from the
    // reader's reply slot. A cancelled caller may never be polled again.
    async fn send(&mut self, item: &mut Option<Vec<u8>>, closing: bool) -> Result<(), String> {
        let (pending, sent) = (self.pending.len() as u64, self.sent as u64);
        let (closed, queued) = (self.closing, item.is_some());
        let perform = rustv_std::rv_borrow!(
            socket [mut] = self, item [mut] = item,
            => Self::perform
        );
        session::rv__ws_output(pending, sent, closed, queued, closing, perform).await
    }

    async fn perform(
        &mut self,
        item: &mut Option<Vec<u8>>,
        (step,): (Output,),
    ) -> Result<u64, String> {
        match step {
            Output::v_Write(offset) => {
                let n = socket_io::send(&mut self.stream, &self.pending[offset as usize..]).await.map_err(error)?;
                self.sent += n;
                Ok(n as u64)
            }
            Output::v_Flush => {
                socket_io::flush(&mut self.stream).await.map_err(error)?;
                self.pending = Vec::new();
                self.sent = 0;
                Ok(0)
            }
            Output::v_Begin(close) => {
                self.pending = item.take().ok_or("missing WebSocket packet")?;
                self.closing = close;
                Ok(self.pending.len() as u64)
            }
        }
    }
}

struct Reply {
    packet: Option<Vec<u8>>,
    close: Option<Message>,
}

struct Reader {
    stream: ReadHalf<Wire>,
    server: bool,
    data: Vec<u8>,
    start: usize,
    active: u64,
    fragments: Vec<u8>,
    reply: Option<Reply>,
}

impl Reader {
    fn advance(&mut self) -> Result<Step<Message>, String> {
        let remaining = &mut self.data[self.start..];
        let Some(frame) = protocol::rv_next_frame(
            Buffer::new(remaining),
            self.server,
            self.active,
            self.fragments.len() as u64,
        )?
        else {
            return Ok(Step::v_NeedBytes);
        };
        let end = (frame.p_header + frame.p_size) as usize;
        let payload = &remaining[frame.p_header as usize..end];
        self.start += end;
        self.active = frame.p_active;
        if frame.p_append {
            self.fragments.extend_from_slice(payload);
        }
        let (reply, message) = protocol::rv_dispatch(
            frame,
            || Arc::from(std::mem::take(&mut self.fragments)),
            || Arc::from(payload),
            |kind| packet(self.server, kind, payload),
        )?;
        if let Some(packet) = reply {
            self.reply = Some(Reply {
                packet: Some(packet),
                close: message,
            });
            return Ok(Step::v_Reply);
        }
        Ok(message.map_or(Step::v_Continue, Step::v_Deliver))
    }

    async fn receive(&mut self, output: &Mutex<Writer>) -> Result<Message, String> {
        let pending = self.reply.is_some();
        let perform = rustv_std::rv_borrow!(
            socket [mut] = self, output [] = output,
            => Self::perform
        );
        session::rv__ws_input(pending, perform).await
    }

    async fn perform(
        &mut self,
        output: &Mutex<Writer>,
        (step,): (Input,),
    ) -> Result<Step<Message>, String> {
        match step {
            Input::v_Advance => self.advance(),
            Input::v_Reply => {
                let reply = self.reply.as_mut().ok_or("missing WebSocket reply")?;
                let mut writer = output.lock().await;
                let sent = writer.send(&mut reply.packet, reply.close.is_some()).await;
                let close = reply.close.take();
                self.reply = None;
                Ok(Step::v_Replied(sent, close))
            }
            Input::v_Read => {
                // Compact between reads, even if hundreds of short
                // frames arrived in the same read.
                if self.start != 0 {
                    self.data.drain(..self.start);
                    self.start = 0;
                }
                read_more(&mut self.stream, &mut self.data).await?;
                Ok(Step::v_Continue)
            }
        }
    }
}

struct Duplex {
    input: Mutex<Reader>,
    output: Mutex<Writer>,
}

#[derive(Clone)]
pub struct WebSocket(Shared<Duplex>, bool);

impl WebSocket {
    async fn new(socket: Wire, server: bool, data: Vec<u8>) -> Self {
        let (input, output) = socket_io::split(socket);
        Self(
            Shared::new(Duplex {
                input: Mutex::new(Reader {
                    stream: input,
                    server,
                    data,
                    start: 0,
                    active: 0,
                    fragments: Vec::new(),
                    reply: None,
                }),
                output: Mutex::new(Writer {
                    stream: output,
                    pending: Vec::new(),
                    sent: 0,
                    closing: false,
                }),
            })
            .await,
            server,
        )
    }

    // Only the opening protocol has a reference to the socket here.
    // The outer listener or connect deadline covers every await.
    async fn opening(&self) -> Result<Arc<Duplex>, String> {
        super::protocol::rv__current(self.0.state.clone())
            .await
            .ok_or_else(|| "socket closed".to_string())
    }
}

pub type Message = protocol::rv_Decoded;

pub(super) fn tls(authority: Option<Arc<[u8]>>) -> Result<Arc<rustls::ClientConfig>, String> {
    // The full SDK can link multiple rustls providers. Choose one explicitly
    // here without changing the process default for the application's clients.
    let roots = if let Some(der) = authority {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(rustls::pki_types::CertificateDer::from(der.as_ref()))
            .map_err(|_| "invalid TLS root certificate")?;
        roots
    } else {
        crate::tls_client::web_roots()?
    };
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    let client = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_safe_default_protocol_versions()
        .map_err(error)?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(client))
}

pub async fn rv_ws_connect(address: String, milliseconds: u64) -> Result<WebSocket, String> {
    let url = crate::url::rustv::rv__url_socket(address)?;
    deadline(
        milliseconds,
        super::protocol::rv_ws_connect(
            url.p_hostname,
            url.p_port,
            url.p_tls,
            url.p_authority,
            url.p_target,
        ),
    )
    .await
}

pub async fn rv_ws_accept(
    listener: Listener,
    milliseconds: u64,
) -> Result<Option<WebSocket>, String> {
    listener
        .inner
        .wait(milliseconds, |inner| async move {
            let tcp = super::incoming(&inner).await.map_err(error)?;
            let socket = WebSocket::new(Box::new(tcp), true, Vec::new()).await;
            super::protocol::rv_ws_accept(socket).await
        })
        .await
}

pub(super) async fn rv_ws_request(
    authority: String,
    path: String,
) -> Result<(String, String), String> {
    let request = protocol::rv_request(authority, path, random::<16>()?)?;
    Ok((request.p_data, request.p_accept))
}

pub(super) async fn rv_ws_open(
    hostname: String,
    port: u64,
    secure: bool,
) -> Result<WebSocket, String> {
    let host = hostname.trim_matches(['[', ']']);
    let port = u16::try_from(port).map_err(error)?;
    let tcp = TcpStream::connect_host(host, port).await.map_err(error)?;
    let socket: Wire = if secure {
        let name = ServerName::try_from(host.to_owned()).map_err(error)?;
        Box::new(crate::tls_client::connect(tls(None)?, name, tcp).await.map_err(error)?)
    } else {
        Box::new(tcp)
    };
    Ok(WebSocket::new(socket, false, Vec::new()).await)
}

pub(super) async fn rv_ws_headers(socket: WebSocket) -> Result<String, String> {
    let opening = socket.opening().await?;
    let mut reader = opening.input.lock().await;
    let Reader { stream, data, .. } = &mut *reader;
    headers(stream, data).await
}

pub(super) async fn rv_ws_handshake(socket: WebSocket, data: String) -> Result<(), String> {
    let opening = socket.opening().await?;
    let mut writer = opening.output.lock().await;
    super::write_parts(&mut writer.stream, data.as_bytes(), &[], super::WriteEnd::v_Flush)
        .await.map_err(error)
}

pub(super) async fn rv_ws_validate(response: String, expected: String) -> Result<(), String> {
    protocol::rv_check_response(response, expected)
}

pub(super) async fn rv_ws_response(request: String) -> Result<String, String> {
    protocol::rv_response(request)
}

pub(super) async fn rv_ws_rejection(reason: String) -> String {
    protocol::rv_rejection(reason)
}

pub(super) async fn rv_ws_send(
    socket: WebSocket,
    kind: u64,
    words: Option<String>,
    data: Arc<[u8]>,
    ms: u64,
) -> Result<Result<bool, String>, String> {
    let body = words.as_deref().map(str::as_bytes).unwrap_or(&data);
    let mut frame = Some(packet(socket.1, kind, body)?);
    let written = socket
        .0
        .wait(ms, |stream| async move {
            stream.output.lock().await.send(&mut frame, kind == 8).await
        })
        .await;
    Ok(written.map(|value| value.is_some()))
}

pub(super) async fn rv_ws_next(socket: WebSocket, ms: u64) -> Result<Option<Message>, String> {
    socket
        .0
        .wait(ms, |stream| async move {
            stream.input.lock().await.receive(&stream.output).await
        })
        .await
}

pub(super) async fn rv_ws_disconnect(socket: WebSocket) {
    super::protocol::rv__disconnect(socket.0.state).await;
}

#[cfg(test)]
mod tests {
    use super::super::{rv_ws_binary, rv_ws_receive, rv_ws_text};
    use super::*;
    use crate::socket_pair::{duplex, TestRead};

    #[test]
    fn incomplete_and_coalesced_frames_share_one_buffer() {
        let first = b"\x81\x85\x37\xfa\x21\x3d\x7f\x9f\x4d\x51\x58";
        let second = b"\x89\x80\x01\x02\x03\x04";
        let mut input = [first.as_slice(), second.as_slice()].concat();
        for n in 0..first.len() {
            let part = Buffer::new(&mut input[..n]);
            assert!(protocol::rv_next_frame(part, true, 0, 0).unwrap().is_none());
            assert_eq!(&input[..first.len()], first);
        }
        let action = protocol::rv_next_frame(Buffer::new(&mut input), true, 0, 0)
            .unwrap()
            .unwrap();
        assert_eq!((action.p_header, action.p_size, action.p_kind), (6, 5, 1));
        assert_eq!(&input[..6], &first[..6]);
        assert_eq!(&input[6..11], b"Hello");
        assert_eq!(&input[11..], second);
        let ping = protocol::rv_next_frame(Buffer::new(&mut input[11..]), true, 0, 0)
            .unwrap()
            .unwrap();
        assert_eq!((ping.p_reply, ping.p_size), (10, 0));
    }

    #[test]
    fn invalid_size_does_not_poison_the_writer() {
        super::super::run_socket_test(async {
            let (wire, mut remote) = duplex(16);
            let socket = WebSocket::new(Box::new(wire), true, Vec::new()).await;
            let invalid: Arc<[u8]> = vec![0; 4 * 1024 * 1024 + 1].into();
            assert_eq!(
                rv_ws_binary(socket.clone(), invalid, 100)
                    .await
                    .unwrap_err(),
                "WebSocket message exceeds 4 MiB"
            );
            rv_ws_text(socket, "ok".into(), 100).await.unwrap();
            let mut frame = [0; 4];
            remote.read_exact(&mut frame).await.unwrap();
            assert_eq!(&frame, b"\x81\x02ok");
        });
    }

    // A three-byte queue stops in the middle of the pong. The next
    // receive must finish that frame before handling the text message.
    #[test]
    fn partial_pong_survives_timeout() {
        super::super::run_socket_test(async {
            let (wire, mut remote) = duplex(3);
            let mut input = packet(false, 9, b"abcdef").unwrap();
            input.extend(packet(false, 1, b"ok").unwrap());
            let socket = WebSocket::new(Box::new(wire), true, input).await;
            assert!(rv_ws_receive(socket.clone(), 10).await.unwrap().is_none());
            let mut reply = [0; 8];
            let pending = rustv_std::launch_job(Box::pin(rv_ws_receive(socket, 1000)));
            let bytes = crate::task_clock::timeout(
                std::time::Duration::from_secs(1),
                remote.read_exact(&mut reply),
            ).await;
            let item = pending.await.unwrap();
            assert_eq!(bytes.unwrap().unwrap(), reply.len());
            assert_eq!(reply, *b"\x8a\x06abcdef");
            assert_eq!(item.unwrap().unwrap().p_text, "ok");
        });
    }

    // A worker can suspend in either direction and resume on another thread.
    #[allow(dead_code)]
    fn check_worker_futures(reader: &mut Reader, writer: &mut Writer, output: &Mutex<Writer>) {
        fn transferable(_: impl Send) {}
        transferable(reader.receive(output));
        transferable(writer.send(&mut None, false));
    }

    // Sending a data frame between two receives must finish the old pong
    // once, including when the reply has left the reader's packet slot.
    #[test]
    fn data_send_resumes_a_partial_pong_once() {
        super::super::run_socket_test(async {
            let (wire, mut remote) = duplex(3);
            let mut input = packet(false, 9, b"abcdef").unwrap();
            input.extend(packet(false, 1, b"next").unwrap());
            let socket = WebSocket::new(Box::new(wire), true, input).await;
            assert!(rv_ws_receive(socket.clone(), 10).await.unwrap().is_none());
            let sending = rustv_std::launch_job(Box::pin(rv_ws_text(socket.clone(), "ok".into(), 2000)));
            let mut frames = [0; 12];
            crate::task_clock::timeout(
                std::time::Duration::from_secs(2),
                remote.read_exact(&mut frames),
            ).await.unwrap().unwrap();
            sending.await.unwrap().unwrap();
            assert_eq!(frames, *b"\x8a\x06abcdef\x81\x02ok");
            let item = rv_ws_receive(socket, 1000).await.unwrap().unwrap();
            assert_eq!(item.p_text, "next");
        });
    }

    #[test]
    fn failed_control_reply_only_preserves_a_peer_close() {
        super::super::run_socket_test(async {
            for kind in [8, 9] {
                let (wire, remote) = duplex(32);
                let input = packet(false, kind, b"").unwrap();
                let socket = WebSocket::new(Box::new(wire), true, input).await;
                drop(remote);
                let result = rv_ws_receive(socket.clone(), 1000).await;
                if kind == 8 {
                    assert_eq!(result.unwrap().unwrap().p_kind, "close");
                } else {
                    assert!(result.is_err());
                }
                assert_eq!(rv_ws_text(socket, "x".into(), 1000).await.unwrap_err(), "socket closed");
            }
        });
    }

    #[test]
    fn partial_data_send_closes_every_handle() {
        super::super::run_socket_test(async {
            let (wire, _remote) = duplex(3);
            let socket = WebSocket::new(Box::new(wire), true, vec![]).await;
            assert_eq!(
                rv_ws_text(socket.clone(), "abcdef".into(), 10)
                    .await
                    .unwrap_err(),
                "network write timed out"
            );
            assert_eq!(
                rv_ws_binary(socket, Arc::from([]), 10).await.unwrap_err(),
                "socket closed"
            );
        });
    }
}
