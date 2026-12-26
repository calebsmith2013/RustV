// SPDX-License-Identifier: GPL-3.0-only
//! Shared, bounded channels. A losing select branch must leave its message queued.
use super::task_cache::state;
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
use super::task_buffer;
use tokio::sync::{mpsc::error, watch, Mutex};
use tokio::time::Instant;

#[derive(Clone)]
pub struct Cancellation(Arc<Signal>);

struct Signal {
    stopped: watch::Sender<bool>,
    parent: Option<Cancellation>,
    deadline: Option<Instant>,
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
        Self::install(state::rv_cancellation())
    }

    fn branch(parent: Cancellation, deadline: Option<Instant>) -> Self {
        let inherited = parent.0.deadline;
        Self::install(state::rv_child(parent, inherited, deadline, |a, b| a < b))
    }

    fn install(token: state::rv__Token<Cancellation, Instant>) -> Self {
        Self(Arc::new(Signal {
            stopped: watch::channel(token.p_stopped).0,
            parent: token.p_parent,
            deadline: token.p_expires,
        }))
    }

    fn lineage(&self) -> impl Iterator<Item = &Self> {
        std::iter::successors(Some(self), |token| token.0.parent.as_ref())
    }

    pub(crate) fn stopped(&self) -> bool {
        let expired = self.0.deadline.is_some_and(|at| Instant::now() >= at);
        let mut lineage = self.lineage();
        state::rv_is_cancelled(expired, || lineage.next().map(|token| *token.0.stopped.borrow()))
    }

    pub(super) fn cancel(&self) -> bool {
        state::rv_cancel(self.stopped(), || self.0.stopped.send_replace(true))
    }

    async fn local(&self) {
        // Subscribe before checking the current value so early and racing signals
        // both work. This sender remains alive for the duration of the wait.
        let mut state = self.0.stopped.subscribe();
        let _ = state.wait_for(|v| *v).await;
    }

    pub(crate) async fn wait(&self) {
        if let Some(at) = self.0.deadline {
            let _ = race(self.signalled(), expires(at), true).await;
        } else {
            self.signalled().await;
        }
    }

    async fn signalled(&self) {
        use state::rv__Listener as Listener;
        match state::rv_wait_cancelled(self.0.parent.is_some(), || self.stopped()) {
            Listener::v_Local => return self.local().await,
            Listener::v_Ready => return,
            Listener::v_Lineage => {}
        }
        // Listen directly. No background forwarding tasks or retained children.
        let signals = self.lineage().map(|token| async move {
            token.local().await;
            Some(())
        });
        first_ready(signals, 0).await;
    }
}

pub async fn rv_cancellation() -> Cancellation {
    Cancellation::new()
}

pub async fn rv_child(parent: Cancellation) -> Cancellation {
    Cancellation::branch(parent, None)
}

// Check the clock even when the timer wheel has not yet delivered its
// wakeup. Cancellation wins a tie with a message at the exact deadline.
async fn expires(at: Instant) {
    let mut sleep = std::pin::pin!(tokio::time::sleep_until(at));
    poll_fn(|cx| {
        if Instant::now() >= at {
            Poll::Ready(())
        } else {
            sleep.as_mut().poll(cx)
        }
    })
    .await
}

pub async fn rv_deadline(parent: Cancellation, milliseconds: u64) -> Cancellation {
    let at = Instant::now().checked_add(Duration::from_millis(milliseconds));
    Cancellation::branch(parent, at)
}

pub async fn rv_cancel(token: Cancellation) -> bool {
    token.cancel()
}

pub async fn rv_is_cancelled(token: Cancellation) -> bool {
    token.stopped()
}

pub async fn rv_wait_cancelled(token: Cancellation) {
    let _wait = rustv_std::trace::waiting("task.wait_cancelled", || None);
    token.wait().await;
}

pub type Sender<T = String> = task_buffer::Sender<T>;

struct Inbox<T> {
    queue: Mutex<task_buffer::Receiver<T>>,
    closing: Cancellation,
    first: AtomicUsize,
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
    let mut endpoints = None;
    state::rv_channel_of(
        capacity,
        usize::MAX as u64,
        tokio::sync::Semaphore::MAX_PERMITS as u64,
        |plan| endpoints = Some((task_buffer::channel(plan.p_capacity as usize), plan.p_first)),
    )?;
    let ((sender, receiver), first) = endpoints.expect("validated channel capacity");
    Ok(Channel {
        p_sender: sender,
        p_receiver: Receiver(Arc::new(Inbox {
            queue: Mutex::new(receiver),
            closing: Cancellation::new(),
            first: AtomicUsize::new(first as usize),
        })),
    })
}

use super::task::policy::{self, rv__SendMode as SendMode};

struct Delivery<T>(Sender<T>, Option<T>);

impl<T> rustv_std::RvAction<(SendMode,), Option<bool>> for Delivery<T> {
    async fn rv_invoke(&mut self, (mode,): (SendMode,)) -> Option<bool> {
        let sender = &self.0;
        let value = self.1.take().expect("single delivery");
        let size = || Some((sender.max_capacity() - sender.capacity(), sender.max_capacity()));
        match mode {
            SendMode::v_Wait => {
                let _wait = rustv_std::trace::waiting("task.send", size);
                sender.send(value).await.ok().map(|()| true)
            }
            SendMode::v_Immediate => match sender.try_send(value) {
                Ok(()) => Some(true),
                Err(error::TrySendError::Full(_)) => Some(false),
                Err(error::TrySendError::Closed(_)) => None,
            },
            SendMode::v_Timed(ms) => {
                let _wait = rustv_std::trace::waiting("task.send_timeout", size);
                match sender.send_timeout(value, Duration::from_millis(ms)).await {
                    Ok(()) => Some(true),
                    Err(error::SendTimeoutError::Timeout(_)) => Some(false),
                    Err(error::SendTimeoutError::Closed(_)) => None,
                }
            }
        }
    }
}

pub async fn rv_send<T>(sender: Sender<T>, value: T) -> Result<(), String> {
    policy::rv_send(Delivery(sender, Some(value))).await
}

pub async fn rv_try_send<T>(sender: Sender<T>, value: T) -> Result<bool, String> {
    policy::rv_try_send(Delivery(sender, Some(value))).await
}

/// A timeout drops the waiter without removing or enqueuing a message.
pub async fn rv_send_timeout<T>(
    sender: Sender<T>,
    value: T,
    milliseconds: u64,
) -> Result<bool, String> {
    policy::rv_send_timeout(milliseconds, Delivery(sender, Some(value))).await
}

// The RustV policy decides which future to poll. Neither future is
// spawned. Dropping this wait unregisters both inputs, and the winning
// payload moves straight into the caller with no Clone or Send bound.
async fn race<T>(
    job: impl Future<Output = T>,
    limit: impl Future<Output = ()>,
    cancellable: bool,
) -> Option<T> {
    use state::{rv__Outcome as Outcome, rv__WaitFor as WaitFor};
    use tokio::task::coop::{has_budget_remaining, unconstrained};
    let mut job = std::pin::pin!(job);
    let mut limit = std::pin::pin!(limit);
    poll_fn(|cx| {
        let available = has_budget_remaining();
        if cancellable && !available {
            // Yield before polling either side of a biased selection.
            cx.waker().wake_by_ref();
            return Poll::Pending;
        }
        let mut output = None;
        let probe = |input| match input {
            WaitFor::v_Job => match job.as_mut().poll(cx) {
                Poll::Ready(value) => {
                    output = Some(value);
                    true
                }
                Poll::Pending => false,
            },
            // A job exhausting its budget on every poll cannot starve
            // the timer. Only lift the budget for that one timer poll.
            WaitFor::v_Limit if available && !has_budget_remaining() => {
                std::pin::pin!(unconstrained(limit.as_mut())).poll(cx).is_ready()
            }
            WaitFor::v_Limit => limit.as_mut().poll(cx).is_ready(),
        };
        let decision = if cancellable {
            state::rv_run_until(probe)
        } else {
            state::rv_timeout(probe)
        };
        match decision {
            Outcome::v_Pending => Poll::Pending,
            Outcome::v_Interrupted => Poll::Ready(None),
            Outcome::v_Finished => Poll::Ready(output),
        }
    }).await
}

// The separately linked HTTP client must use the same cancellation
// order and cooperative budget as a socket in the base SDK.
#[doc(hidden)]
pub async fn until<T>(token: &Cancellation, job: impl Future<Output = T>) -> Option<T> {
    race(job, token.wait(), true).await
}

use policy::rv__Timer as Timer;

async fn limited<T>(mode: Timer, job: impl Future<Output = T>) -> Option<T> {
    let Timer::v_Timed(ms) = mode else {
        return race(job, std::future::ready(()), false).await;
    };
    // Durations beyond the host's clock range have no reachable timeout.
    let Some(at) = Instant::now().checked_add(Duration::from_millis(ms)) else {
        return Some(job.await);
    };
    race(job, tokio::time::sleep_until(at), false).await
}

pub(super) async fn timed<T>(ms: u64, job: impl Future<Output = T>) -> Option<T> {
    limited(policy::rv__timer(ms).await, job).await
}

// Borrow the pinned future for a single decision. Dropping either adapter
// leaves no timer, watcher or queued send running on a separate task.
pub(super) struct Timed<F>(pub(super) F);

impl<T, F: Future<Output = T> + Unpin> rustv_std::RvAction<(Timer,), Option<T>> for Timed<F> {
    async fn rv_invoke(&mut self, (mode,): (Timer,)) -> Option<T> {
        // A ready queue or join must remain observable after a long
        // sequence of immediate polls spends the task's cooperative
        // budget. Lift it only for this one bounded runtime probe.
        // Never bypass cooperative limits for arbitrary user callbacks.
        if matches!(mode, Timer::v_Poll) {
            limited(mode, tokio::task::coop::unconstrained(&mut self.0)).await
        } else {
            limited(mode, &mut self.0).await
        }
    }
}

pub(super) struct Until<'a, F>(pub(super) &'a Cancellation, pub(super) F);

impl<T, F: Future<Output = T> + Unpin> rustv_std::RvAction<(), Option<T>> for Until<'_, F> {
    async fn rv_invoke(&mut self, (): ()) -> Option<T> {
        until(self.0, &mut self.1).await
    }
}

pub async fn rv_wait_cancelled_timeout(token: Cancellation, milliseconds: u64) -> bool {
    // The callable adapter requires a Send future. Give both callbacks
    // independent handles so they never borrow the cancellation parameter.
    let probe = token.clone();
    let wait = std::pin::pin!(async move { token.wait().await });
    policy::rv_wait_cancelled_timeout(milliseconds, async move || probe.stopped(), Timed(wait)).await
}

pub async fn rv_send_until<T>(
    sender: Sender<T>,
    value: T,
    token: Cancellation,
) -> Result<bool, String> {
    let send = std::pin::pin!(rv_send(sender, value));
    policy::rv_send_until(Until(&token, send)).await
}

pub async fn rv_close<T>(receiver: Receiver<T>) {
    policy::rv_close(Shutdown(&receiver.0)).await
}

struct Shutdown<'a, T>(&'a Inbox<T>);

impl<T> rustv_std::RvAction<(bool,), ()> for Shutdown<'_, T> {
    async fn rv_invoke(&mut self, (notify,): (bool,)) {
        if notify {
            self.0.closing.cancel();
        } else {
            self.0.queue.lock().await.close();
        }
    }
}

pub async fn rv_receive<T>(receiver: Receiver<T>) -> Option<T> {
    use state::rv__Take as Take;
    let _wait = rustv_std::trace::waiting("task.receive", || {
        receiver.0.queue.try_lock().ok().map(|q| (q.len(), q.max_capacity()))
    });
    let mut queue = receiver.0.queue.lock().await;
    let closing = &receiver.0.closing;
    match state::rv_receive(!queue.is_empty(), closing.stopped()) {
        Take::v_Drain => return queue.recv().await,
        Take::v_Listen => {
            if let Some(message) = race(queue.recv(), closing.local(), true).await {
                return message;
            }
        }
        Take::v_Seal => {}
    }
    queue.close();
    queue.recv().await
}

pub async fn rv_try_receive<T>(receiver: Receiver<T>) -> Result<Option<T>, String> {
    let mut queue = receiver.0.queue.try_lock().ok();
    let mut output = None;
    let found = super::task_cache::state::rv_try_receive(queue.is_some(), || {
        match queue.as_mut().expect("exclusive receiver").try_recv() {
            Ok(value) => {
                output = Some(value);
                Some(true)
            }
            Err(error::TryRecvError::Empty) => Some(false),
            Err(error::TryRecvError::Disconnected) => None,
        }
    })?;
    debug_assert_eq!(found, output.is_some());
    Ok(output)
}

// Keep even non-Clone payloads in the caller. Losing the race drops
// the pending read here, before returning control to the caller.
async fn store_message<T>(output: &mut Option<T>, read: impl Future<Output = Option<T>>) -> bool {
    *output = read.await;
    output.is_some()
}

pub async fn rv_receive_timeout<T>(receiver: Receiver<T>, milliseconds: u64) -> Option<T> {
    let mut output = None;
    let found = {
        let read = std::pin::pin!(store_message(&mut output, rv_receive(receiver)));
        policy::rv_receive_timeout(milliseconds, Timed(read)).await
    };
    if found { output } else { None }
}

pub async fn rv_receive_until<T>(receiver: Receiver<T>, token: Cancellation) -> Option<T> {
    let mut output = None;
    let found = {
        let read = std::pin::pin!(store_message(&mut output, rv_receive(receiver)));
        policy::rv_receive_until(Until(&token, read)).await
    };
    if found { output } else { None }
}

// Each wait owns its registration. Dropping the selection unregisters
// every loser, including the ancestors of a cancelled child token.
async fn first_ready<T, F: Future<Output = Option<T>>>(
    futures: impl Iterator<Item = F>,
    first: usize,
) -> Option<Selected<T>> {
    use super::task_cache::state::{rv__sweep, rv__Sweep as Sweep};
    let mut waits: Vec<_> = futures.map(|work| Some(Box::pin(work))).collect();
    poll_fn(|cx| {
        let mut received = None;
        let choice = rv__sweep(first as u64, waits.len() as u64, |index| {
            poll_slot(&mut waits[index as usize], cx, &mut received)
        });
        match choice {
            Sweep::v_Closed => Poll::Ready(None),
            Sweep::v_Waiting => Poll::Pending,
            Sweep::v_Ready(index) => Poll::Ready(Some(Selected {
                p_index: index,
                p_value: received.expect("ready input"),
            })),
        }
    })
    .await
}

pub async fn rv_select<T>(receivers: RvList<Receiver<T>>) -> Option<Selected<T>> {
    // Rotate once per call. The same call keeps its starting position
    // across wakeups, even when another select polls the same queues.
    static FIRST: AtomicUsize = AtomicUsize::new(0);
    let start = super::task_cache::state::rv_select(receivers.len() as u64, || {
        FIRST.fetch_add(1, Ordering::Relaxed) as u64
    })? as usize;
    first_ready(receivers.elements().map(rv_receive), start).await
}

pub async fn rv_select_timeout<T>(
    receivers: RvList<Receiver<T>>,
    milliseconds: u64,
) -> Option<Selected<T>> {
    let count = receivers.len() as u64;
    let mut output = None;
    let found = {
        let read = std::pin::pin!(store_message(&mut output, rv_select(receivers)));
        policy::rv_select_timeout(count, milliseconds, Timed(read)).await
    };
    if found { output } else { None }
}

pub async fn rv_select_until<T>(
    receivers: RvList<Receiver<T>>,
    token: Cancellation,
) -> Option<Selected<T>> {
    let count = receivers.len() as u64;
    let mut output = None;
    let found = {
        let read = std::pin::pin!(store_message(&mut output, rv_select(receivers)));
        policy::rv_select_until(count, Until(&token, read)).await
    };
    if found { output } else { None }
}

#[derive(Clone)]
pub struct Choice<T, U> {
    pub p_left: Option<T>,
    pub p_right: Option<U>,
    pub p_cancelled: bool,
    pub p_timed_out: bool,
    pub p_closed: bool,
}

fn poll_slot<T, F: Future<Output = Option<T>> + Unpin>(
    slot: &mut Option<F>,
    cx: &mut std::task::Context<'_>,
    output: &mut Option<T>,
) -> Option<bool> {
    match std::pin::Pin::new(slot.as_mut()?).poll(cx) {
        Poll::Ready(Some(value)) => {
            *output = Some(value);
            Some(true)
        }
        Poll::Ready(None) => {
            *slot = None;
            None
        }
        Poll::Pending => Some(false),
    }
}

pub async fn rv_select_pair<T, U>(
    left: Receiver<T>,
    right: Receiver<U>,
    token: Cancellation,
    milliseconds: u64,
) -> Choice<T, U> {
    use super::task_cache::state::{rv__Choice as ChoiceState, rv__Interest as Interest, rv_select_pair};
    let at = Instant::now().checked_add(Duration::from_millis(milliseconds));
    let timer = async {
        match at {
            Some(at) => expires(at).await,
            None => std::future::pending().await,
        }
    };
    let mut clock = std::pin::pin!(timer);
    let mut cancelled = std::pin::pin!(token.wait());
    let cursor = left.clone();
    let mut first = None;
    let a = std::pin::pin!(rv_receive(left));
    let b = std::pin::pin!(rv_receive(right));
    let mut a = Some(a);
    let mut b = Some(b);
    poll_fn(|cx| {
        let mut p_left = None;
        let mut p_right = None;
        let choice = rv_select_pair(
            || *first.get_or_insert_with(|| cursor.0.first.fetch_add(1, Ordering::Relaxed) as u64),
            |interest| match interest {
                Interest::v_Cancellation => Some(cancelled.as_mut().poll(cx).is_ready()),
                Interest::v_Deadline => Some(clock.as_mut().poll(cx).is_ready()),
                Interest::v_Left => poll_slot(&mut a, cx, &mut p_left),
                Interest::v_Right => poll_slot(&mut b, cx, &mut p_right),
            },
        );
        crate::test::selected(match choice {
            ChoiceState::v_Pending => return Poll::Pending,
            ChoiceState::v_Cancelled => "cancelled",
            ChoiceState::v_TimedOut => "timer",
            ChoiceState::v_Closed => "closed",
            ChoiceState::v_Left => "left",
            ChoiceState::v_Right => "right",
        });
        Poll::Ready(Choice {
            p_left,
            p_right,
            p_cancelled: matches!(choice, ChoiceState::v_Cancelled),
            p_timed_out: matches!(choice, ChoiceState::v_TimedOut),
            p_closed: matches!(choice, ChoiceState::v_Closed),
        })
    })
    .await
}
