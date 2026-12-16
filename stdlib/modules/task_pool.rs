// SPDX-License-Identifier: GPL-3.0-only
//! Reusable asynchronous workers with ordered, cancellable task scopes.
use super::task_channels::Cancellation;
use futures_util::FutureExt;
use rustv_std::RvList;
use std::{
    collections::VecDeque,
    future::Future,
    panic::AssertUnwindSafe,
    pin::Pin,
    sync::{Arc, Mutex},
};
use tokio::{
    sync::{Mutex as AsyncMutex, Notify, OwnedSemaphorePermit, Semaphore},
    task::JoinSet,
};

struct Job {
    family: Arc<Cancellation>,
    work: Pin<Box<dyn Future<Output = ()> + Send>>,
    slot: OwnedSemaphorePermit,
}

#[derive(Default)]
struct Waiting {
    jobs: VecDeque<Job>,
    closed: bool,
}

struct Queue {
    waiting: Mutex<Waiting>,
    available: Notify,
    slots: Arc<Semaphore>,
}

tokio::task_local! {
    static WORKER: (Arc<Queue>, u64);
}

impl Queue {
    fn current(&self) -> Option<u64> {
        WORKER
            .try_with(|(queue, index)| std::ptr::eq(self, &**queue).then_some(*index))
            .ok()
            .flatten()
    }

    async fn serve(&self) {
        // Release both the queue slot and the registered wakeup before
        // running user code. Only idle workers should receive new jobs.
        while let Some(job) = self.next().await {
            drop(job.slot);
            job.work.await;
        }
    }

    async fn next(&self) -> Option<Job> {
        loop {
            // Register before checking the queue. Concurrent notifications
            // must wake distinct idle workers, even on a burst of jobs.
            let ready = self.available.notified();
            tokio::pin!(ready);
            ready.as_mut().enable();
            {
                let mut waiting = self.waiting.lock().unwrap();
                if waiting.closed || !waiting.jobs.is_empty() {
                    return waiting.jobs.pop_front();
                }
            }
            ready.await;
        }
    }

    fn discard(&self, family: &Arc<Cancellation>) {
        // Dropping a job wakes its scope. Never do that under the queue lock.
        let mut discarded = Vec::new();
        let mut waiting = self.waiting.lock().unwrap();
        for _ in 0..waiting.jobs.len() {
            let job = waiting.jobs.pop_front().unwrap();
            if Arc::ptr_eq(family, &job.family) {
                discarded.push(job);
            } else {
                waiting.jobs.push_back(job);
            }
        }
        drop(waiting);
        drop(discarded);
    }
}

struct Workers {
    queue: Arc<Queue>,
    count: u64,
    tasks: AsyncMutex<JoinSet<()>>,
}

#[derive(Clone)]
pub struct Pool(Arc<Workers>);

pub async fn rv_pool(workers: u64) -> Result<Pool, String> {
    if !(1..=4096).contains(&workers) {
        return Err("worker count must be between 1 and 4096".into());
    }
    let queue = Arc::new(Queue {
        waiting: Mutex::default(),
        available: Notify::new(),
        slots: Arc::new(Semaphore::new(workers as usize)),
    });
    let mut tasks = JoinSet::new();
    for index in 0..workers {
        let worker = queue.clone();
        tasks.spawn(WORKER.scope((worker.clone(), index), async move { worker.serve().await }));
    }
    Ok(Pool(Arc::new(Workers {
        queue,
        count: workers,
        tasks: AsyncMutex::new(tasks),
    })))
}

pub async fn rv_pool_size(pool: Pool) -> u64 {
    pool.0.count
}

pub async fn rv_worker_index(pool: Pool) -> Option<u64> {
    pool.0.queue.current()
}

pub async fn rv_close_pool(pool: Pool) -> Result<(), String> {
    let queue = &pool.0.queue;
    if queue.current().is_some() {
        return Err("a worker cannot close its own pool".into());
    }
    queue.waiting.lock().unwrap().closed = true;
    queue.slots.close();
    queue.available.notify_waiters();
    let mut tasks = pool.0.tasks.lock().await;
    let mut failed = false;
    while let Some(result) = tasks.join_next().await {
        failed |= result.is_err();
    }
    if failed {
        Err("pool worker failed".into())
    } else {
        Ok(())
    }
}

// One body owns a scope. Copies can submit while it is open, but do not
// extend its lifetime. Keep results in order without serializing execution.
struct State<T> {
    sealed: bool,
    error: Option<String>,
    output: Vec<Option<T>>,
    pending: usize,
}

pub struct Batch<T> {
    state: Mutex<State<T>>,
    queue: Arc<Queue>,
    stop: Arc<Cancellation>,
    sealed: Cancellation,
    drained: Notify,
}

pub type Scope<T> = Arc<Batch<T>>;

impl<T> Batch<T> {
    fn fail(&self, error: String) {
        {
            let mut state = self.state.lock().unwrap();
            if state.error.is_some() {
                return;
            }
            state.error = Some(error);
            state.sealed = true;
        }
        self.sealed.cancel();
        self.stop.cancel();
        self.queue.discard(&self.stop);
    }

    async fn join(&self) -> Result<RvList<T>, String> {
        self.state.lock().unwrap().sealed = true;
        self.sealed.cancel();
        while self.state.lock().unwrap().pending != 0 {
            self.drained.notified().await;
        }
        let (error, items) = {
            let mut state = self.state.lock().unwrap();
            (state.error.take(), std::mem::take(&mut state.output))
        };
        match error {
            Some(error) => Err(error),
            None => Ok(RvList::from_vec(
                items.into_iter().map(Option::unwrap).collect(),
            )),
        }
    }
}

struct Owner<T>(Option<Scope<T>>);
impl<T> Drop for Owner<T> {
    fn drop(&mut self) {
        if let Some(scope) = self.0.take() {
            scope.fail("task scope cancelled".into());
        }
    }
}

pub async fn rv_scope<T>(
    pool: Pool,
    body: impl AsyncFnOnce(Scope<T>) -> Result<(), String>,
) -> Result<RvList<T>, String> {
    let queue = &pool.0.queue;
    if queue.current().is_some() {
        return Err("a worker cannot wait on its own pool".into());
    }
    if queue.waiting.lock().unwrap().closed {
        return Err("worker pool is closed".into());
    }
    let scope = Arc::new(Batch {
        state: Mutex::new(State {
            sealed: false,
            error: None,
            output: Vec::new(),
            pending: 0,
        }),
        queue: queue.clone(),
        stop: Arc::new(Cancellation::new()),
        sealed: Cancellation::new(),
        drained: Notify::new(),
    });
    let mut owner = Owner(Some(scope.clone()));
    // A failed child can interrupt a body blocked on another child.
    tokio::select! {
        biased;
        _ = scope.stop.wait() => (),
        result = AssertUnwindSafe(body(scope.clone())).catch_unwind() => {
            match result {
                Ok(Ok(())) => (),
                Ok(Err(error)) => scope.fail(error),
                Err(_) => scope.fail("task scope body panicked".into()),
            }
        }
    }
    let result = scope.join().await;
    owner.0 = None;
    result
}

struct Child<T>(Scope<T>);

impl<T> Drop for Child<T> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap();
        state.pending -= 1;
        if state.pending == 0 {
            self.0.drained.notify_one();
        }
    }
}

impl<T> Child<T> {
    async fn run(self, index: usize, work: impl Future<Output = Result<T, String>>) {
        let scope = &self.0;
        tokio::select! {
            biased;
            _ = scope.stop.wait() => (),
            result = AssertUnwindSafe(work).catch_unwind() => {
                match result {
                    Ok(Ok(value)) => scope.state.lock().unwrap().output[index] = Some(value),
                    Ok(Err(error)) => scope.fail(error),
                    Err(_) => scope.fail("task scope child panicked".into()),
                }
            }
        }
    }
}

pub async fn rv_fork<T, U, TryJob, Fut>(
    scope: Scope<U>,
    value: T,
    function: TryJob,
) -> Result<(), String>
where
    U: Send + 'static,
    TryJob: FnOnce(T) -> Fut,
    Fut: Future<Output = Result<U, String>> + Send + 'static,
{
    let queue = &scope.queue;
    if queue.current().is_some() {
        return Err("a worker cannot submit to its own pool".into());
    }
    if scope.state.lock().unwrap().sealed {
        return Err("task scope is closed".into());
    }
    let slot = tokio::select! {
        biased;
        _ = scope.sealed.wait() => return Err("task scope is closed".into()),
        slot = queue.slots.clone().acquire_owned() => slot.map_err(|_| "worker pool is closed")?,
    };
    let work = function(value);
    // Sealing and shutdown race with an awaited permit. Recheck both
    // under the locks that linearize admission before committing the job.
    let mut waiting = queue.waiting.lock().unwrap();
    if waiting.closed {
        return Err("worker pool is closed".into());
    }
    let mut state = scope.state.lock().unwrap();
    if state.sealed {
        return Err("task scope is closed".into());
    }
    let index = state.output.len();
    state.output.push(None);
    state.pending += 1;
    waiting.jobs.push_back(Job {
        family: scope.stop.clone(),
        work: Box::pin(Child(scope.clone()).run(index, work)),
        slot,
    });
    drop(state);
    drop(waiting);
    queue.available.notify_one();
    Ok(())
}
