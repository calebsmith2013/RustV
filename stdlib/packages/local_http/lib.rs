// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! Read-only HTTP/1 for local applications. Share the RustV request
//! decoder and response writer with the native server.
use rustv_modules::{http_listener as wire, task_buffer, task_gate::Mutex as AsyncMutex, task_set::Jobs};
use rustv_std::prelude::TaskFuture;
use std::{
    net::Ipv4Addr,
    sync::{Arc, Mutex},
    time::Duration,
};
use rustv_modules::task_clock::timeout;
use tokio::{
    net::{TcpListener, TcpStream},
    task::JoinHandle,
};

#[allow(unused, nonstandard_style)]
mod policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/local_page.rs"));
}

#[allow(unused, nonstandard_style)]
mod application {
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/local_listener.rs"));
}

#[cfg(test)]
mod tests;

#[cfg(test)]
const MAX_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone)]
pub struct Page {
    status: u64,
    content_type: String,
    body: Arc<str>,
}

/// A prepared response is cheap to clone across RustV calls.
pub fn page(status: u64, kind: String, body: String) -> Result<Page, String> {
    let content_type = policy::rv__page_type(status, kind, body.len() as u64)?;
    Ok(Page { status, content_type, body: body.into() })
}

fn plain(status: u64, body: &str) -> Page {
    Page {
        status,
        content_type: "text/plain; charset=utf-8".into(),
        body: body.into(),
    }
}


#[derive(Clone)]
pub struct Request {
    pub p_method: String,
    pub p_path: String,
    pub p_query: String,
    send: Arc<Mutex<Option<task_buffer::Sender<Page>>>>,
}

pub fn reply(request: Request, page: Page) -> Result<(), String> {
    let sender = request
        .send
        .lock()
        .map_err(|_| "reply lock failed")?
        .take();
    policy::rv__page_receipt(sender.map(|tx| tx.try_send(page).is_ok()))
}

async fn dispatch(
    input: Result<rustv_modules::http_stream::Request, u64>,
    queue: task_buffer::Sender<Request>,
) -> Page {
    let req = match input {
        Ok(req) => req,
        Err(status) => {
            let (code, message) = policy::rv__page_failure(status);
            return plain(code, &message);
        }
    };
    let (tx, mut rx) = task_buffer::channel(1);
    let request = Request {
        p_method: req.p_method,
        p_path: req.p_path,
        p_query: req.p_query,
        send: Arc::new(Mutex::new(Some(tx))),
    };
    if queue.try_send(request).is_err() {
        return plain(503, "busy");
    }
    rx.recv().await.unwrap_or_else(|| plain(503, "unavailable"))
}

async fn connection(
    mut stream: TcpStream,
    port: u16,
    queue: task_buffer::Sender<Request>,
    deadline: Duration,
) {
    let connection = async {
        let input = wire::read(&mut stream, 0, port).await?;
        let page = dispatch(input.request, queue).await;
        let fields = policy::rv__page_headers(page.status).into_vec();
        wire::write(
            &mut stream,
            input.head,
            input.legacy,
            page.status,
            page.content_type,
            rustv_std::RvList::from_vec(fields),
            page.body.as_bytes(),
        )
        .await
    };
    let _ = timeout(deadline, connection).await;
}

struct Serving {
    listener: TcpListener,
    port: u16,
    queue: task_buffer::Sender<Request>,
    stop: task_buffer::Receiver<()>,
    active: Jobs<()>,
}

impl rustv_std::RvAction<(u64,), Result<Option<u64>, String>> for Serving {
    async fn rv_invoke(&mut self, (deadline,): (u64,)) -> Result<Option<u64>, String> {
        use policy::rv__PageWait as Wait;
        use std::future::{poll_fn, Future};
        use std::task::Poll;

        let _listening = self.active.listening();
        let mut stop = std::pin::pin!(self.stop.recv());
        poll_fn(|cx| {
            if !tokio::task::coop::has_budget_remaining() {
                cx.waker().wake_by_ref();
                return Poll::Pending;
            }
            let event = policy::rv__page_poll(self.active.len() as u64, deadline, |which| {
                match which {
                    Wait::v_Stop => stop.as_mut().poll(cx).is_ready().then_some(Ok(None)),
                    Wait::v_Complete => self.active.poll_join_next(cx).is_ready()
                        .then(|| Ok(Some(self.active.len() as u64))),
                    Wait::v_Accept => {
                        let Poll::Ready(result) = self.listener.poll_accept(cx) else {
                            return None;
                        };
                        Some(result.map(|(stream, _)| {
                            self.active.spawn(connection(
                                stream, self.port, self.queue.clone(), Duration::from_millis(deadline),
                            ));
                            Some(self.active.len() as u64)
                        }).map_err(|e| e.to_string()))
                    }
                }
            });
            event.map_or(Poll::Pending, Poll::Ready)
        }).await
    }
}

async fn serve(mut serving: Serving, capacity: u64) -> Result<(), String> {
    let grace = application::rv__local_serve(capacity, &mut serving).await?;
    drop(serving.listener);
    drop(serving.queue);
    // Already accepted connections share one deadline for flushing replies.
    let _ = timeout(Duration::from_millis(grace), async {
        while serving.active.join_next().await.is_some() {}
    })
    .await;
    Ok(())
}

struct Worker {
    stop: Option<task_buffer::Sender<()>>,
    task: JoinHandle<Result<(), String>>,
}

struct State {
    requests: AsyncMutex<task_buffer::Receiver<Request>>,
    shutdown: AsyncMutex<Option<Worker>>,
}

#[derive(Clone)]
pub struct Listener {
    pub p_port: u64,
    state: Arc<State>,
}

/// Pass zero to let the OS pick an available loopback port.
pub fn listen(port: u64) -> TaskFuture<Result<Listener, String>> {
    Box::pin(async move {
        let (port, capacity) = application::rv__local_bind(port).await?;
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, port as u16))
            .await
            .map_err(|e| e.to_string())?;
        let port = socket.local_addr().map_err(|e| e.to_string())?.port();
        let (queue, requests) = task_buffer::channel(capacity as usize);
        let (tx, rx) = task_buffer::channel(1);
        let serving = Serving { listener: socket, port, queue, stop: rx, active: Jobs::new() };
        let task = tokio::spawn(serve(serving, capacity));
        Ok(Listener {
            p_port: port.into(),
            state: Arc::new(State {
                requests: AsyncMutex::new(requests),
                shutdown: AsyncMutex::new(Some(Worker { stop: Some(tx), task })),
            }),
        })
    })
}

struct Waiting<'a>(&'a mut task_buffer::Receiver<Request>);

impl rustv_std::RvAction<(), Result<Option<(Request, bool)>, String>> for Waiting<'_> {
    async fn rv_invoke(&mut self, (): ()) -> Result<Option<(Request, bool)>, String> {
        let Some(request) = self.0.recv().await else { return Ok(None); };
        let open = request
            .send
            .lock()
            .map_err(|_| "reply lock failed")?
            .as_ref()
            .is_some_and(|s| !s.is_closed());
        Ok(Some((request, open)))
    }
}

pub fn next(listener: Listener, milliseconds: u64) -> TaskFuture<Result<Option<Request>, String>> {
    Box::pin(async move {
        let wait = application::rv__local_wait(milliseconds).await?;
        let receive = async {
            let mut queue = listener.state.requests.lock().await;
            application::rv__local_receive(&mut Waiting(&mut queue)).await.map(Some)
        };
        match wait {
            None => receive.await,
            Some(ms) => timeout(Duration::from_millis(ms), receive).await.unwrap_or(Ok(None)),
        }
    })
}

use application::rv__LocalStop as Stop;

struct Stopping<'a>(&'a mut Option<Worker>);

impl rustv_std::RvAction<(Stop,), Result<(), String>> for Stopping<'_> {
    async fn rv_invoke(&mut self, (step,): (Stop,)) -> Result<(), String> {
        let worker = self.0.as_mut().expect("live listener worker");
        match step {
            Stop::v_Signal => {
                let sender = worker.stop.take().expect("pending stop signal");
                sender.try_send(()).map_err(|_| "worker already stopped".into())
            }
            Stop::v_Join => (&mut worker.task).await.map_err(|e| e.to_string())?,
            Stop::v_Retire => {
                *self.0 = None;
                Ok(())
            }
        }
    }
}

pub fn shutdown(listener: Listener) -> TaskFuture<Result<(), String>> {
    Box::pin(async move {
        let mut state = listener.state.shutdown.lock().await;
        let worker = state.as_ref().map(|worker| worker.stop.is_some());
        application::rv__local_shutdown(worker, &mut Stopping(&mut state)).await
    })
}
