// SPDX-License-Identifier: GPL-3.0-only
//! Native task groups, ordered concurrency and cancellable operations.
use super::task_cache::state;
use super::task_channels::{timed, until, Cancellation, Timed, Until};
use rustv_std::RvList;
use std::{future::Future, sync::Arc, time::Duration};
use super::task_set::Jobs;

// Access both fields under the same lock. The executor owns futures and
// wakeups, while the scheduler counts jobs until they leave the set.
struct Members<T> {
    set: Jobs<T>,
    jobs: state::rv__Jobs,
}

pub struct TaskSet<T> {
    tasks: std::sync::Mutex<Members<T>>,
    consumer: crate::task_gate::Mutex<()>,
}
pub type Group<T> = Arc<TaskSet<T>>;

pub async fn rv_group<T>() -> Group<T> {
    Arc::new(TaskSet {
        tasks: std::sync::Mutex::new(Members {
            set: Jobs::new(),
            jobs: state::rv_group(),
        }),
        consumer: crate::task_gate::Mutex::new(()),
    })
}

pub async fn rv_submit<T, U, F, Fut>(group: Group<U>, value: T, function: F)
where
    U: Send + 'static,
    F: FnOnce(T) -> Fut,
    Fut: Future<Output = U> + Send + 'static,
{
    let job = function(value);
    let mut tasks = group.tasks.lock().unwrap();
    tasks.set.spawn(rustv_std::trace::child(job));
    tasks.jobs = state::rv_submit(tasks.jobs.clone());
}

pub async fn rv_next<T: 'static>(group: Group<T>) -> Result<Option<T>, String> {
    // Each group has one consumer waker. Serialize receives, but release
    // the task-set lock between polls so other tasks can submit more work.
    let _wait = rustv_std::trace::waiting("task.next", || None);
    let _consumer = group.consumer.lock().await;
    let _listening = group.tasks.lock().unwrap().set.listening();
    use state::{rv_next as next, rv__Join as Join};
    std::future::poll_fn(|cx| {
        use std::task::Poll;
        let mut output = None;
        let outcome = next(|| {
            // Reacquire per poll, including after a cancelled completion.
            let ready = {
                let mut tasks = group.tasks.lock().unwrap();
                let result = tasks.set.poll_join_next(cx);
                if matches!(&result, Poll::Ready(Some(_))) {
                    tasks.jobs = state::rv__collected(tasks.jobs.clone());
                }
                debug_assert_eq!(state::rv_pending(tasks.jobs.clone()), tasks.set.len() as u64);
                result
            };
            match ready {
                Poll::Pending => Join::v_Pending,
                Poll::Ready(None) => Join::v_Empty,
                Poll::Ready(Some(Ok(value))) => {
                    output = Some(value);
                    Join::v_Ready
                }
                Poll::Ready(Some(Err(error))) if error.is_cancelled() => Join::v_Cancelled,
                Poll::Ready(Some(Err(error))) => Join::v_Failed(error.to_string()),
            }
        });
        match outcome {
            Ok(None) => Poll::Pending,
            Ok(Some(found)) => {
                debug_assert_eq!(found, output.is_some());
                Poll::Ready(Ok(output))
            }
            Err(issue) => Poll::Ready(Err(issue)),
        }
    }).await
}

async fn completion<T: 'static>(output: &mut Option<T>, group: Group<T>) -> Result<bool, String> {
    // A pending poll_join_next leaves the job in the group on interruption.
    *output = rv_next(group).await?;
    Ok(output.is_some())
}

pub async fn rv_next_timeout<T: 'static>(
    group: Group<T>,
    milliseconds: u64,
) -> Result<Option<Option<T>>, String> {
    let mut output = None;
    let decision = {
        let read = std::pin::pin!(completion(&mut output, group));
        policy::rv_next_timeout(milliseconds, Timed(read)).await?
    };
    Ok(decision.map(|found| if found { output } else { None }))
}

pub async fn rv_pending<T: 'static>(group: Group<T>) -> u64 {
    state::rv_pending(group.tasks.lock().unwrap().jobs.clone())
}

pub async fn rv_cancel_group<T: 'static>(group: Group<T>) {
    // Never wait on the consumer lock. A consumer might itself be waiting
    // for one of the tasks we are about to stop.
    let mut tasks = group.tasks.lock().unwrap();
    let (jobs, abort) = state::rv_cancel_group(tasks.jobs.clone());
    if abort {
        tasks.set.abort_all();
        tasks.jobs = jobs;
    }
}

// A named action keeps the group and results in a single owner. The
// runtime moves each value directly from the group into its output.
struct Collect<T, U> {
    group: Group<T>,
    output: Vec<U>,
}

impl<T: 'static> rustv_std::RvAction<(), Result<bool, String>> for Collect<T, T> {
    async fn rv_invoke(&mut self, (): ()) -> Result<bool, String> {
        let Some(value) = rv_next(self.group.clone()).await? else {
            return Ok(false);
        };
        self.output.push(value);
        Ok(true)
    }
}

impl<T: 'static> rustv_std::RvAction<(bool,), Result<bool, String>>
    for Collect<Result<T, String>, T>
{
    async fn rv_invoke(&mut self, (keep,): (bool,)) -> Result<bool, String> {
        let Some(value) = rv_next(self.group.clone()).await? else {
            return Ok(false);
        };
        let value = value?;
        if keep {
            self.output.push(value);
        }
        Ok(true)
    }
}

pub async fn rv_gather<T: 'static>(group: Group<T>) -> Result<RvList<T>, String> {
    let mut jobs = Collect {
        group,
        output: Vec::new(),
    };
    super::task::policy::rv_gather(&mut jobs).await?;
    Ok(RvList::from_vec(jobs.output))
}

pub async fn rv_try_gather<T: 'static>(
    group: Group<Result<T, String>>,
) -> Result<RvList<T>, String> {
    let mut jobs = Collect {
        group: group.clone(),
        output: Vec::new(),
    };
    super::task::policy::rv_try_gather(&mut jobs, move || rv_cancel_group(group.clone())).await?;
    Ok(RvList::from_vec(jobs.output))
}

use super::task::policy::{self, rv__MapStep as MapStep};

// The job set aborts unfinished work when the caller drops its future. Each
// output moves directly into the slot for its original input, without Clone.
struct Mapping<T, F, U> {
    input: RvList<T>,
    function: F,
    jobs: Jobs<(usize, Result<U, String>)>,
    output: Vec<Option<U>>,
}

impl<T, F, U> Mapping<T, F, U> {
    fn new(input: RvList<T>, function: F) -> Self {
        Self { input, function, jobs: Jobs::new(), output: Vec::new() }
    }

    fn finish(self) -> RvList<U> {
        RvList::from_vec(self.output.into_iter().map(Option::unwrap).collect())
    }
}

impl<T: Clone, F, Fut, U> rustv_std::RvAction<(MapStep,), Result<(), String>> for Mapping<T, F, U>
where
    F: Fn(T) -> Fut,
    Fut: Future<Output = Result<U, String>> + Send + 'static,
    U: Send + 'static,
{
    async fn rv_invoke(&mut self, (step,): (MapStep,)) -> Result<(), String> {
        match step {
            MapStep::v_Advance(start, end) => {
                self.output.reserve((end - start) as usize);
                for index in start..end {
                    let next = self.input.as_slice()[index as usize].clone();
                    self.output.push(None);
                    let job = (self.function)(next);
                    self.jobs.spawn(rustv_std::trace::child(async move {
                        (index as usize, job.await)
                    }));
                }
                let (index, value) = self.jobs.join_next().await
                    .expect("pending parallel task")
                    .map_err(|error| error.to_string())?;
                self.output[index] = Some(value?);
            }
            MapStep::v_Stop => self.jobs.shutdown().await,
        }
        Ok(())
    }
}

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
    let count = values.len() as u64;
    let mut mapping = Mapping::new(values, function);
    policy::rv_try_map(count, limit, &mut mapping).await?;
    Ok(mapping.finish())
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
    let count = values.len() as u64;
    let mut mapping = Mapping::new(values, move |value| {
        let job = function(value);
        async move { Ok(job.await) }
    });
    policy::rv_map_limit(count, limit, &mut mapping).await?;
    Ok(mapping.finish())
}

pub async fn rv_parallel_map<T, U, F, Fut>(values: RvList<T>, function: F) -> RvList<U>
where
    T: Clone + Send + Sync + 'static,
    U: Send + 'static,
    F: Fn(T) -> Fut,
    Fut: Future<Output = U> + Send + 'static,
{
    let workers = tokio::runtime::Handle::current().metrics().num_workers();
    let count = values.len() as u64;
    let mut mapping = Mapping::new(values, move |value| {
        let job = function(value);
        async move { Ok(job.await) }
    });
    policy::rv_parallel_map(count, workers as u64, &mut mapping)
        .await
        .expect("parallel task failed");
    mapping.finish()
}

pub async fn rv_timeout<T, U>(
    value: T,
    milliseconds: u64,
    function: impl AsyncFnOnce(T) -> U,
) -> Option<U> {
    timed(milliseconds, function(value)).await
}

pub async fn rv_run_until<T, U>(
    value: T,
    token: Cancellation,
    function: impl AsyncFnOnce(T) -> U,
) -> Option<U> {
    until(&token, async { function(value).await }).await
}

// Keep mutable callbacks in the caller's future. The same RustV policy
// drives ordinary and cancellable retries. Evaluate every input once.
#[doc(hidden)]
#[macro_export]
macro_rules! __rustv_attempts {
    (@run $token:expr, $attempts:expr, $delay:expr, $maximum:expr, $callback:expr) => {{
        let token: Option<$crate::task::Cancellation> = $token;
        let attempts: u64 = $attempts;
        let first: u64 = $delay;
        let cap: u64 = $maximum;
        #[allow(unused_mut)]
        let mut callback = $callback;
        async move {
            use $crate::task::RetryStep;
            let mut state = $crate::task::retry_plan(attempts, first, cap)?;
            loop {
                let outcome: Result<_, String> = callback(state.p_number).await;
                match $crate::task::retry_step(state, outcome.is_ok(), token.as_ref()) {
                    RetryStep::v_Finish => return outcome.map(Some),
                    RetryStep::v_Cancelled => return Ok(None),
                    RetryStep::v_Wait(delay, next) => {
                        $crate::task::backoff(delay).await;
                        state = next;
                    }
                }
            }
        }
    }};
    ($attempts:expr, $delay:expr, $maximum:expr, $callback:expr) => {{
        let job = $crate::__rustv_attempts!(@run None, $attempts, $delay, $maximum, $callback);
        async move { job.await.map(|value| value.expect("uncancelled retry")) }
    }};
    ($token:expr, $attempts:expr, $delay:expr, $maximum:expr, $callback:expr) => {{
        let token = $token;
        let job = $crate::__rustv_attempts!(@run Some(token.clone()), $attempts, $delay, $maximum, $callback);
        async move { $crate::task::cancellable(token, job).await.map(Option::flatten) }
    }};
}

#[doc(hidden)]
pub fn retry_step(
    state: super::task::RetryPlan,
    succeeded: bool,
    token: Option<&Cancellation>,
) -> super::task::RetryStep {
    super::task_cache::state::rv_retry_until(
        state,
        succeeded,
        !succeeded && token.is_some_and(Cancellation::stopped),
    )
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
    until(&token, job).await.transpose()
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

pub async fn rv_next_until<T: 'static>(
    group: Group<T>,
    token: Cancellation,
) -> Result<Option<Option<T>>, String> {
    let mut output = None;
    let decision = {
        let read = std::pin::pin!(completion(&mut output, group));
        policy::rv_next_until(Until(&token, read)).await?
    };
    Ok(decision.map(|found| if found { output } else { None }))
}
