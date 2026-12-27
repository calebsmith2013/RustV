// SPDX-License-Identifier: GPL-3.0-only
// Exercise the SDK adapter with the production rustls verifier and a
// test-only root. Interrupt and suspend both halves of a real TCP stream.
#[allow(dead_code)]
mod client {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/tls_client.rs"));
}
#[allow(dead_code)]
mod wire {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/socket_io.rs"));
}
mod net {
    pub(crate) use super::wire as socket_io;
}
mod poll_pair;

use rustls::{pki_types::ServerName, ClientConfig, RootCertStore};
use std::{
    io,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll},
    time::Duration,
};
use tokio::io::{AsyncRead as _, AsyncWrite as _, ReadBuf};
use wire::{AsyncRead, AsyncWrite};

struct Fragmented {
    stream: tokio::net::TcpStream,
    reads: usize,
    writes: usize,
    zero: bool,
}

fn pause(counter: &mut usize, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
    *counter += 1;
    match *counter {
        1 => Poll::Ready(Err(io::ErrorKind::Interrupted.into())),
        n if n % 5 == 2 => {
            cx.waker().wake_by_ref();
            Poll::Pending
        }
        _ => Poll::Ready(Ok(())),
    }
}

impl AsyncRead for Fragmented {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        target: &mut [u8],
    ) -> Poll<io::Result<usize>> {
        std::task::ready!(pause(&mut self.reads, cx))?;
        let size = 211.min(target.len());
        let mut fragment = ReadBuf::new(&mut target[..size]);
        std::task::ready!(Pin::new(&mut self.stream).poll_read(cx, &mut fragment))?;
        Poll::Ready(Ok(fragment.filled().len()))
    }
}

impl AsyncWrite for Fragmented {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.zero {
            return Poll::Ready(Ok(0));
        }
        std::task::ready!(pause(&mut self.writes, cx))?;
        Pin::new(&mut self.stream).poll_write(cx, &bytes[..bytes.len().min(127)])
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        std::task::ready!(pause(&mut self.writes, cx))?;
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        std::task::ready!(pause(&mut self.writes, cx))?;
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

async fn run() {
    let args: Vec<_> = std::env::args().collect();
    let mode = args[1].as_str();
    let mut roots = RootCertStore::empty();
    roots.add(std::fs::read(&args[2]).unwrap().into()).unwrap();
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let mut config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();
    config.alpn_protocols = vec![b"http/1.1".to_vec()];
    let host = if mode == "wrong" {
        "other.example.test"
    } else {
        "127.0.0.1"
    };
    let server = ServerName::try_from(host).unwrap();
    let stream = tokio::net::TcpStream::connect(&args[3]).await.unwrap();
    stream.set_nodelay(true).unwrap();
    let socket = Fragmented {
        stream,
        reads: 0,
        writes: 0,
        zero: mode == "zero",
    };
    let result = client::connect(Arc::new(config), server, socket).await;
    match mode {
        "wrong" => {
            let error = result.err().expect("wrong subject accepted");
            assert_eq!(error.kind(), io::ErrorKind::InvalidData);
            assert!(error.to_string().contains("certificate"), "{error}");
        }
        "handshake" => assert_eq!(result.err().unwrap().kind(), io::ErrorKind::UnexpectedEof),
        "zero" => assert_eq!(result.err().unwrap().kind(), io::ErrorKind::WriteZero),
        _ => {
            let (mut reader, mut writer) = wire::split(result.unwrap());
            let write = async {
                let body: Vec<_> = (0..131_091).map(|n| (n % 251) as u8).collect();
                for part in body.chunks(68_000) {
                    let mut sent = 0;
                    while sent < part.len() {
                        let n = wire::send(&mut writer, &part[sent..]).await.unwrap();
                        assert!(n > 0);
                        sent += n;
                    }
                    wire::flush(&mut writer).await.unwrap();
                }
            };
            let read = async {
                let mut body = Vec::new();
                let result = loop {
                    match wire::append(&mut reader, &mut body).await {
                        Ok(0) => break Ok(body.len()),
                        Ok(_) => {}
                        Err(error) => break Err(error),
                    }
                };
                if mode == "unclean" {
                    assert_eq!(result.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
                } else {
                    assert_eq!(result.unwrap(), 98_347);
                }
                let expected: Vec<_> = (0..98_347).map(|i| (i % 239) as u8).collect();
                assert_eq!(body.len(), expected.len());
                assert!(body == expected);
            };
            poll_pair::both(write, read).await;
            if mode != "unclean" {
                wire::shutdown(&mut writer).await.unwrap();
                let issue = wire::send(&mut writer, b"late").await.unwrap_err();
                assert_eq!(issue.kind(), io::ErrorKind::BrokenPipe);
            }
        }
    }
}

fn main() {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(Duration::from_secs(15), run())
                .await
                .unwrap()
        });
}
