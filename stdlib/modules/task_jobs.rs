// SPDX-License-Identifier: GPL-3.0-only
//! Native task groups, ordered concurrency and cancellable operations.
use super::task_channels::Cancellation;
use rustv_std::RvList;
use std::{future::Future, sync::Arc, time::Duration};
use tokio::task::JoinSet;

pub struct TaskSet<T> {
    tasks: std::sync::Mutex<JoinSet<T>>,
    consumer: tokio::sync::Mutex<()>,
}
pub type Group<T> = Arc<TaskSet<T>>;

pub async fn rv_group<T>() -> Group<T> {
    Arc::new(TaskSet {
        tasks: std::sync::Mutex::new(JoinSet::new()),
        consumer: tokio::sync::Mutex::new(()),
    })
}

pub async fn rv_submit<T, U, F, Fut>(group: Group<U>, value: T, function: F)
where
    U: Send + 'static,
    F: FnOnce(T) -> Fut,
    Fut: Future<Output = U> + Send + 'static,
{
    let job = function(value);
    group.tasks.lock().unwrap().spawn(job);
}

pub async fn rv_next<T: 'static>(group: Group<T>) -> Result<Option<T>, String> {
    // A JoinSet stores one consumer waker. Serialize receives, but release
    // the task-set lock between polls so other tasks can submit more work.
    let _consumer = group.consumer.lock().await;
    loop {
        match std::future::poll_fn(|cx| group.tasks.lock().unwrap().poll_join_next(cx)).await {
            None => return Ok(None),
            Some(Ok(value)) => return Ok(Some(value)),
            Some(Err(error)) if error.is_cancelled() => continue,
            Some(Err(error)) => return Err(error.to_string()),
        }
    }
}

pub async fn rv_next_timeout<T: 'static>(
    group: Group<T>,
    milliseconds: u64,
) -> Result<Option<Option<T>>, String> {
    // poll_join_next leaves the pending job in the set on timeout.
    tokio::time::timeout(Duration::from_millis(milliseconds), rv_next(group))
        .await
        .ok()
        .transpose()
}

pub async fn rv_pending<T: 'static>(group: Group<T>) -> u64 {
    group.tasks.lock().unwrap().len() as u64
}

pub async fn rv_cancel_group<T: 'static>(group: Group<T>) {
    // Never wait on the consumer lock. A consumer might itself be waiting
    // for one of the tasks we are about to stop.
    group.tasks.lock().unwrap().abort_all();
}

pub async fn rv_gather<T: 'static>(group: Group<T>) -> Result<RvList<T>, String> {
    let mut results = Vec::new();
    while let Some(value) = rv_next(group.clone()).await? {
        results.push(value);
    }
    Ok(RvList::from_vec(results))
}

pub async fn rv_try_gather<T: 'static>(
    group: Group<Result<T, String>>,
) -> Result<RvList<T>, String> {
    let mut results = Vec::new();
    loop {
        match rv_next(group.clone()).await {
            Ok(None) => return Ok(RvList::from_vec(results)),
            Ok(Some(Ok(value))) => results.push(value),
            Err(error) | Ok(Some(Err(error))) => {
                rv_cancel_group(group.clone()).await;
                while !matches!(rv_next(group.clone()).await, Ok(None)) {}
                return Err(error);
            }
        }
    }
}

/// A JoinSet aborts unfinished work on drop, including when the caller
/// itself is cancelled. Record indices so a slow first job cannot block
/// the next submission while another worker is free.
pub async fn rv_try_map<T, U, TryJob, Fut>(
    values: RvList<T>,
    limit: u64,
    function: TryJob,
) -> Result<RvList<U>, String>
where
    T: Clone + Send + Sync + 'static,
    U: Send + 'static,
    TryJob: Fn(T) -> Fut,
    Fut: Future<Output = Result<U, String>> + Send + 'static,
{
    if limit == 0 {
        return Err("parallel map needs a positive limit".into());
    }
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    let mut jobs = JoinSet::new();
    let mut input = values.elements().enumerate();
    let mut output = Vec::with_capacity(values.len());
    loop {
        while jobs.len() < limit {
            let Some((index, value)) = input.next() else {
                break;
            };
            output.push(None);
            let job = function(value);
            jobs.spawn(async move { (index, job.await) });
        }
        let Some(done) = jobs.join_next().await else {
            break;
        };
        match done.map_err(|error| error.to_string()) {
            Ok((index, Ok(value))) => output[index] = Some(value),
            Ok((_, Err(error))) | Err(error) => {
                jobs.shutdown().await;
                return Err(error);
            }
        }
    }
    Ok(RvList::from_vec(
        output.into_iter().map(Option::unwrap).collect(),
    ))
}

pub async fn rv_map_limit<T, U, F, Fut>(
    values: RvList<T>,
    limit: u64,
    function: F,
) -> Result<RvList<U>, String>
where
    T: Clone + Send + Sync + 'static,
    U: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: Future<Output = U> + Send + 'static,
{
    rv_try_map(values, limit, |value| {
        let job = function(value);
        async move { Ok(job.await) }
    })
    .await
}

pub async fn rv_parallel_map<T, U, F, Fut>(values: RvList<T>, function: F) -> RvList<U>
where
    T: Clone + Send + Sync + 'static,
    U: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: Future<Output = U> + Send + 'static,
{
    let limit = tokio::runtime::Handle::current()
        .metrics()
        .num_workers()
        .max(1);
    rv_map_limit(values, limit as u64, function)
        .await
        .expect("parallel task failed")
}

pub async fn rv_timeout<T, U>(
    value: T,
    milliseconds: u64,
    function: impl AsyncFnOnce(T) -> U,
) -> Option<U> {
    tokio::time::timeout(Duration::from_millis(milliseconds), function(value))
        .await
        .ok()
}

pub async fn rv_run_until<T, U>(
    value: T,
    token: Cancellation,
    function: impl AsyncFnOnce(T) -> U,
) -> Option<U> {
    tokio::select! {
        biased;
        _ = token.wait() => None,
        result = async { function(value).await } => Some(result),
    }
}

// Keep a concrete closure in the same future as its caller. Routing a
// lending AsyncFnMut through another generic async function can prevent
// the backend from proving that a submitted job is Send. The normal API
// and inline calls share this loop and evaluate every input just once.
#[doc(hidden)]
#[macro_export]
macro_rules! __rustv_attempts {
    ($attempts:expr, $delay:expr, $maximum:expr, $callback:expr) => {{
        let attempts: u64 = $attempts;
        let first: u64 = $delay;
        let cap: u64 = $maximum;
        #[allow(unused_mut)]
        let mut callback = $callback;
        async move {
            if attempts == 0 {
                return Err(String::from("retry needs a positive attempt count"));
            }
            let mut delay = first.min(cap);
            for attempt in 1..=attempts {
                let outcome: Result<_, String> = callback(attempt).await;
                match outcome {
                    Err(_) if attempt < attempts => {
                        $crate::task::backoff(delay).await;
                        delay = delay.saturating_mul(2).min(cap);
                    }
                    result => return result,
                }
            }
            unreachable!()
        }
    }};
    ($token:expr, $attempts:expr, $delay:expr, $max:expr, $callback:expr) => {
        $crate::task::cancellable(
            $token,
            $crate::__rustv_attempts!($attempts, $delay, $max, $callback),
        )
    };
}

#[doc(hidden)]
pub async fn backoff(delay: u64) {
    if delay == 0 {
        tokio::task::yield_now().await;
    } else {
        tokio::time::sleep(Duration::from_millis(delay)).await;
    }
}

#[doc(hidden)]
pub async fn cancellable<T>(
    token: Cancellation,
    job: impl Future<Output = Result<T, String>>,
) -> Result<Option<T>, String> {
    tokio::select! {
        biased;
        _ = token.wait() => Ok(None),
        outcome = job => outcome.map(Some),
    }
}

pub async fn rv_retry<T>(
    attempts: u64,
    delay_ms: u64,
    maximum_ms: u64,
    function: impl AsyncFnMut(u64) -> Result<T, String>,
) -> Result<T, String> {
    __rustv_attempts!(attempts, delay_ms, maximum_ms, function).await
}

pub async fn rv_retry_until<T>(
    token: Cancellation,
    attempts: u64,
    delay_ms: u64,
    maximum_ms: u64,
    function: impl AsyncFnMut(u64) -> Result<T, String>,
) -> Result<Option<T>, String> {
    __rustv_attempts!(token, attempts, delay_ms, maximum_ms, function).await
}
