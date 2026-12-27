// SPDX-License-Identifier: GPL-3.0-only
// Framed transport shared by Unix sockets and Windows named pipes.
use crate::io::pipelines::{self, rv__LocalWait as Wait};
use std::future::{poll_fn, Future};

// Lend the pinned operation to RustV for one wait. A single poll can
// never be queued behind an earlier accept or wait for a timer tick.
struct Request<F>(F);

impl<T, E, F> rustv_std::RvAction<(Wait,), Option<Result<T, String>>> for Request<F>
where
    E: std::fmt::Display,
    F: Future<Output = Result<T, E>> + Unpin,
{
    async fn rv_invoke(&mut self, (wait,): (Wait,)) -> Option<Result<T, String>> {
        let result = match wait {
            Wait::v_Poll => {
                use std::task::Poll;
                poll_fn(|cx| Poll::Ready(match std::pin::Pin::new(&mut self.0).poll(cx) {
                    Poll::Ready(output) => Some(output),
                    Poll::Pending => None,
                })).await?
            }
            Wait::v_Unlimited => (&mut self.0).await,
            Wait::v_Timed(ms) => {
                crate::task_clock::timeout(Duration::from_millis(ms), &mut self.0).await.ok()?
            }
        };
        Some(result.map_err(|error| error.to_string()))
    }
}

async fn bounded<T: Clone, E: std::fmt::Display>(
    interval: Wait,
    operation: impl Future<Output = Result<T, E>>,
) -> Result<T, String> {
    pipelines::rv__local_message(interval, Request(std::pin::pin!(operation))).await
}

async fn accept_with(
    ms: u64,
    operation: impl Future<Output = io::Result<LocalStream>>,
) -> Result<Option<LocalStream>, String> {
    pipelines::rv_local_accept(ms, Request(std::pin::pin!(operation))).await
}

use crate::io::pipelines::rv__Peer as Peer;

// Keep the address and timer in one concrete operation. Nesting two
// lending AsyncFn callbacks here prevents the backend from proving
// that a submitted job can move between executor threads.
impl rustv_std::RvAction<(u64,), Result<Peer<LocalStream>, String>> for Dial {
    async fn rv_invoke(&mut self, (delay,): (u64,)) -> Result<Peer<LocalStream>, String> {
        if delay != 0 {
            rustv_std::budget::pause(Duration::from_millis(delay)).await;
        }
        self.open().await
    }
}

async fn connect_with(operation: Dial) -> Result<Option<LocalStream>, String> {
    bounded(operation.interval.clone(), pipelines::rv_local_connect(operation)).await
}

impl LocalConnection {
    // Keep the guard out of the future. A caller can change the next
    // interval while this operation is waiting for a reader or writer.
    fn interval(&self) -> Wait {
        self.interval.read().unwrap().clone()
    }
}

pub async fn rv_local_timeout(stream: LocalStream, timeout_ms: u64) {
    let interval = pipelines::rv_local_timeout(timeout_ms).await;
    *stream.interval.write().unwrap() = interval;
}

mod frames {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/io_frame.rs"));
}

#[cfg(windows)]
pub async fn rv_local_write_line(stream: LocalStream, line: String) -> Result<(), String> {
    bounded(stream.interval(), async {
        let packet = frames::rustv::rv_local_write_line(line);
        let mut writer = stream.writer.lock().await;
        crate::net::write_parts(&mut *writer, &[], packet.as_bytes(), crate::net::WriteEnd::v_Flush).await
    })
    .await
}

struct LocalInput<R> {
    stream: R,
    pending: Vec<u8>,
    offset: usize,
}

trait LocalBytes {
    async fn append(&mut self, data: &mut Vec<u8>, maximum: usize) -> io::Result<usize>;
}

#[cfg(any(windows, test))]
impl<R: tokio::io::AsyncRead + Unpin> LocalBytes for R {
    async fn append(&mut self, data: &mut Vec<u8>, maximum: usize) -> io::Result<usize> {
        crate::net::socket_io::extend(self, data, maximum, maximum).await
    }
}

impl<R: LocalBytes> LocalInput<R> {
    fn new(stream: R) -> Self {
        Self { stream, pending: Vec::new(), offset: 0 }
    }

    async fn next(&mut self, maximum: u64) -> io::Result<Option<String>> {
        use frames::rustv::{rv__local_page, rv__LocalPage as Page};
        let mut checked = 0;
        let mut eof = false;
        loop {
            let bytes = &self.pending[self.offset..];
            let plan = rv__local_page(maximum, checked, bytes.len() as u64, eof,
                                      |i| bytes[i as usize].into()).map_err(io::Error::other)?;
            match plan {
                Page::v_Closed => return Ok(None),
                Page::v_Take(size, consumed) => {
                    let text = std::str::from_utf8(&bytes[..size as usize]).map(str::to_owned);
                    self.offset += consumed as usize;
                    if self.pending.capacity() > 65536 {
                        self.pending = self.pending[self.offset..].to_vec();
                        self.offset = 0;
                    }
                    return text.map(Some).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e));
                }
                Page::v_More(limit) => {
                    checked = bytes.len() as u64;
                    if self.offset != 0 {
                        self.pending.drain(..self.offset);
                        self.offset = 0;
                    }
                    let n = limit as usize;
                    eof = self.stream.append(&mut self.pending, n).await? == 0;
                }
            }
        }
    }
}

pub async fn rv_local_read_line(
    stream: LocalStream,
    max_bytes: u64,
) -> Result<Option<String>, String> {
    bounded(stream.interval(), async {
        stream.reader.lock().await.next(max_bytes).await
    })
    .await
}

#[cfg(test)]
#[path = "../tests/unit/local_input.rs"]
mod local_input_tests;

// The thread can outlive the socket when standard input is blocked.
// Its owner closes the transport on EOF or on the first terminal error.
fn pump_stdin(mut write: impl FnMut(&[u8]) -> io::Result<usize>) {
    use io::Read;
    let mut input = io::stdin().lock();
    let mut block = [0u8; 8192];
    let _ = frames::rustv::rv_local_forward_stdin(block.len() as u64, |step| {
        let start = step.p_start as usize;
        let part = &mut block[start..start + step.p_count as usize];
        let result = if step.p_reading { input.read(part) } else { write(part) };
        match result {
            Ok(n) => Ok(Some(n as u64)),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    });
}
