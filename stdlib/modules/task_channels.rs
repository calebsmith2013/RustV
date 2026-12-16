// SPDX-License-Identifier: GPL-3.0-only
//! Shared, bounded channels. A losing select branch must leave its message queued.
use rustv_std::RvList;
use std::{
    future::{poll_fn, Future},
    sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    },
    task::Poll,
    time::Duration,
};
use tokio::sync::{mpsc, watch, Mutex};

#[derive(Clone)]
pub struct Cancellation(Arc<Signal>);

struct Signal {
    stopped: watch::Sender<bool>,
    parent: Option<Cancellation>,
}

impl Drop for Signal {
    fn drop(&mut self) {
        // Iteratively release long, otherwise unreferenced ancestor chains.
        while let Some(Cancellation(parent)) = self.parent.take() {
            let Some(mut signal) = Arc::into_inner(parent) else {
                break;
            };
            self.parent = signal.parent.take();
        }
    }
}

impl Cancellation {
    pub(super) fn new() -> Self {
        Self::branch(None)
    }

    fn branch(parent: Option<Cancellation>) -> Self {
        Self(Arc::new(Signal {
            stopped: watch::channel(false).0,
            parent,
        }))
    }

    fn lineage(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |token| token.0.parent.as_ref())
    }

    fn stopped(&self) -> bool {
        self.lineage().any(|token| *token.0.stopped.borrow())
    }

    pub(super) fn cancel(&self) -> bool {
        !self.stopped() && !self.0.stopped.send_replace(true)
    }

    async fn local(&self) {
        // Subscribe before checking the current value so early and racing signals
        // both work. This sender remains alive for the duration of the wait.
        let mut state = self.0.stopped.subscribe();
        let _ = state.wait_for(|v| *v).await;
    }

    pub(super) async fn wait(&self) {
        if self.0.parent.is_none() {
            return self.local().await;
        }
        if self.stopped() {
            return;
        }
        // Listen directly. No background forwarding tasks or retained children.
        use futures_util::{stream::FuturesUnordered, StreamExt};
        let mut signals: FuturesUnordered<_> = self.lineage().map(Self::local).collect();
        signals.next().await;
    }
}

pub async fn rv_cancellation() -> Cancellation {
    Cancellation::new()
}

pub async fn rv_child(parent: Cancellation) -> Cancellation {
    Cancellation::branch(Some(parent))
}

pub async fn rv_cancel(token: Cancellation) -> bool {
    token.cancel()
}

pub async fn rv_is_cancelled(token: Cancellation) -> bool {
    token.stopped()
}

pub async fn rv_wait_cancelled(token: Cancellation) {
    token.wait().await;
}

pub type Sender<T = String> = mpsc::Sender<T>;

struct Inbox<T> {
    queue: Mutex<mpsc::Receiver<T>>,
    closing: Cancellation,
}

pub struct Receiver<T = String>(Arc<Inbox<T>>);

impl<T> Clone for Receiver<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

#[derive(Clone)]
pub struct Channel<T = String> {
    pub p_sender: Sender<T>,
    pub p_receiver: Receiver<T>,
}

#[derive(Clone)]
pub struct Selected<T> {
    pub p_index: u64,
    pub p_value: T,
}

pub async fn rv_channel(capacity: u64) -> Result<Channel, String> {
    rv_channel_of(capacity).await
}

pub async fn rv_channel_of<T>(capacity: u64) -> Result<Channel<T>, String> {
    let n = usize::try_from(capacity).map_err(|_| "capacity too large")?;
    if n == 0 || n > tokio::sync::Semaphore::MAX_PERMITS {
        return Err("invalid channel capacity".into());
    }
    let (sender, receiver) = mpsc::channel(n);
    Ok(Channel {
        p_sender: sender,
        p_receiver: Receiver(Arc::new(Inbox {
            queue: Mutex::new(receiver),
            closing: Cancellation::new(),
        })),
    })
}

pub async fn rv_send<T>(sender: Sender<T>, value: T) -> Result<(), String> {
    sender.send(value).await.map_err(|e| e.to_string())
}

pub async fn rv_try_send<T>(sender: Sender<T>, value: T) -> Result<bool, String> {
    match sender.try_send(value) {
        Ok(()) => Ok(true),
        Err(mpsc::error::TrySendError::Full(_)) => Ok(false),
        Err(mpsc::error::TrySendError::Closed(_)) => Err("channel closed".into()),
    }
}

/// Time covers queueing for capacity. A timeout drops the waiter without
/// removing a value already in the queue or enqueuing this one later.
pub async fn rv_send_timeout<T>(
    sender: Sender<T>,
    value: T,
    milliseconds: u64,
) -> Result<bool, String> {
    if milliseconds == 0 {
        return rv_try_send(sender, value).await;
    }
    match sender
        .send_timeout(value, Duration::from_millis(milliseconds))
        .await
    {
        Ok(()) => Ok(true),
        Err(mpsc::error::SendTimeoutError::Timeout(_)) => Ok(false),
        Err(mpsc::error::SendTimeoutError::Closed(_)) => Err("channel closed".into()),
    }
}

pub async fn rv_wait_cancelled_timeout(token: Cancellation, milliseconds: u64) -> bool {
    tokio::time::timeout(Duration::from_millis(milliseconds), token.wait())
        .await
        .is_ok()
}

pub async fn rv_send_until<T>(
    sender: Sender<T>,
    value: T,
    token: Cancellation,
) -> Result<bool, String> {
    tokio::select! {
        biased;
        _ = token.wait() => Ok(false),
        sent = rv_send(sender, value) => sent.map(|_| true),
    }
}

pub async fn rv_close<T>(receiver: Receiver<T>) {
    // An idle receive may own the lock. Wake it before waiting for exclusive access.
    receiver.0.closing.cancel();
    receiver.0.queue.lock().await.close();
}

pub async fn rv_receive<T>(receiver: Receiver<T>) -> Option<T> {
    let mut queue = receiver.0.queue.lock().await;
    tokio::select! {
        biased;
        _ = receiver.0.closing.wait() => {
            queue.close();
            queue.recv().await
        },
        message = queue.recv() => message,
    }
}

pub async fn rv_try_receive<T>(receiver: Receiver<T>) -> Result<Option<T>, String> {
    let Ok(mut queue) = receiver.0.queue.try_lock() else {
        return Ok(None);
    };
    match queue.try_recv() {
        Ok(value) => Ok(Some(value)),
        Err(mpsc::error::TryRecvError::Empty) => Ok(None),
        Err(mpsc::error::TryRecvError::Disconnected) => Err("channel closed".into()),
    }
}

pub async fn rv_receive_timeout<T>(receiver: Receiver<T>, milliseconds: u64) -> Option<T> {
    tokio::time::timeout(Duration::from_millis(milliseconds), rv_receive(receiver))
        .await
        .ok()
        .flatten()
}

pub async fn rv_receive_until<T>(receiver: Receiver<T>, token: Cancellation) -> Option<T> {
    tokio::select! {
        biased;
        _ = token.wait() => None,
        message = rv_receive(receiver) => message,
    }
}

pub async fn rv_select<T>(receivers: RvList<Receiver<T>>) -> Option<Selected<T>> {
    let mut waits: Vec<_> = receivers
        .elements()
        .map(|r| Some(Box::pin(rv_receive(r))))
        .collect();
    if waits.is_empty() {
        return None;
    }
    // Vary the first queue across calls. Stop polling immediately on the first
    // value. Spawning a receive per channel could consume multiple messages.
    static FIRST: AtomicUsize = AtomicUsize::new(0);
    let start = FIRST.fetch_add(1, Ordering::Relaxed) % waits.len();
    poll_fn(|cx| {
        let mut pending = false;
        for offset in 0..waits.len() {
            let index = (start + offset) % waits.len();
            let Some(wait) = &mut waits[index] else {
                continue;
            };
            match wait.as_mut().poll(cx) {
                Poll::Ready(Some(value)) => {
                    return Poll::Ready(Some(Selected {
                        p_index: index as u64,
                        p_value: value,
                    }));
                }
                Poll::Ready(None) => waits[index] = None,
                Poll::Pending => pending = true,
            }
        }
        if pending {
            Poll::Pending
        } else {
            Poll::Ready(None)
        }
    })
    .await
}

pub async fn rv_select_timeout<T>(
    receivers: RvList<Receiver<T>>,
    milliseconds: u64,
) -> Option<Selected<T>> {
    tokio::time::timeout(Duration::from_millis(milliseconds), rv_select(receivers))
        .await
        .ok()
        .flatten()
}

pub async fn rv_select_until<T>(
    receivers: RvList<Receiver<T>>,
    token: Cancellation,
) -> Option<Selected<T>> {
    tokio::select! {
        biased;
        _ = token.wait() => None,
        message = rv_select(receivers) => message,
    }
}
