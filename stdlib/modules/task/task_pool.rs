// SPDX-License-Identifier: GPL-3.0-only
//! Reusable asynchronous workers with ordered, cancellable task scopes.
use super::task_channels::{until, Cancellation};
use super::task_cache::state;
use rustv_std::RvList;
use std::{
    future::{poll_fn, Future},
    panic::AssertUnwindSafe,
    pin::Pin,
    sync::{Arc, Mutex},
    task::Poll,
};
use super::task_set::Jobs;
use super::task_worker;
use crate::task_gate::{Mutex as AsyncMutex, MutexGuard, Permit, Semaphore};

struct Job {
    family: Arc<Cancellation>,
    work: Pin<Box<dyn Future<Output = ()> + Send>>,
    slot: Permit,
}

struct Work<T> {
    order: Option<state::rv__WorkLine>,
    payloads: Vec<Option<T>>,
}

impl<T> Work<T> {
    // Keep the scheduling index unique even while a payload is borrowed.
    fn new() -> Self {
        Self { order: Some(state::rv__work_line()), payloads: Vec::new() }
    }

    // The index recycles empty entries before assigning a new offset.
    fn post(&mut self, item: T) {
        let (order, slot) = state::rv__work_post(self.order.take().unwrap());
        self.order = Some(order);
        let slot = slot as usize;
        if slot == self.payloads.len() {
            self.payloads.push(Some(item));
        } else {
            debug_assert!(self.payloads[slot].is_none());
            self.payloads[slot] = Some(item);
        }
    }

    // A pending poll holds neither the lock nor a reference to a slot.
    fn poll(&mut self, closed: bool) -> Poll<Option<T>> {
        use state::rv__WorkStep as Step;
        let (order, step) = state::rv__work_next(self.order.take().unwrap(), closed);
        self.order = Some(order);
        match step {
            Step::v_Wait => Poll::Pending,
            Step::v_Stop => Poll::Ready(None),
            Step::v_Run(id) => Poll::Ready(Some(self.payloads[id as usize].take().unwrap())),
        }
    }

    // Return ownership to the caller. A destructor may submit another
    // job and must run only after the queue lock has been released.
    fn discard(&mut self, belongs: impl Fn(&T) -> bool) -> Vec<T> {
        let mut removed = Vec::new();
        self.order = Some(state::rv__work_cancel(self.order.take().unwrap(), |id| {
            let slot = &mut self.payloads[id as usize];
            if !belongs(slot.as_ref().unwrap()) { return false; }
            removed.push(slot.take().unwrap());
            true
        }));
        removed
    }
}

struct Waiting {
    jobs: Work<Job>,
    closed: bool,
}

struct Queue {
    workers: state::rv__Workers,
    waiting: Mutex<Waiting>,
    available: Semaphore,
    slots: Arc<Semaphore>,
}

impl Queue {
    fn current(&self) -> Option<u64> {
        task_worker::current(self, self.workers.clone())
    }

    async fn serve(&self) {
        // Return the admission slot before running the accepted job.
        while let Some(job) = self.next().await {
            drop(job.slot);
            job.work.await;
        }
    }

    async fn next(&self) -> Option<Job> {
        loop {
            // Each submission posts one wake. A discarded job can leave
            // a stale wake, so always recheck under the queue lock.
            self.available.enter().await;
            let mut waiting = self.waiting.lock().unwrap();
            let closed = waiting.closed;
            if let Poll::Ready(next) = waiting.jobs.poll(closed) { return next; }
        }
    }

    fn discard(&self, family: &Arc<Cancellation>) {
        // Dropping a job wakes its scope. Never do that under the queue lock.
        let discarded = self.waiting.lock().unwrap().jobs.discard(|job| {
            Arc::ptr_eq(family, &job.family)
        });
        drop(discarded);
    }
}

struct Workers {
    queue: Arc<Queue>,
    tasks: AsyncMutex<Jobs<()>>,
}

#[derive(Clone)]
pub struct Pool(Arc<Workers>);

pub async fn rv_pool(workers: u64) -> Result<Pool, String> {
    let mut queue = None;
    let mut tasks = Jobs::new();
    state::rv_pool(workers, |index, plan| {
        let worker = queue.get_or_insert_with(|| Arc::new(Queue {
            waiting: Mutex::new(Waiting { jobs: Work::new(), closed: false }),
            available: Semaphore::empty(state::rv_pool_size(plan.clone()) as usize),
            slots: Arc::new(Semaphore::new(state::rv_pool_size(plan.clone()) as usize)),
            workers: plan,
        })).clone();
        tasks.spawn(task_worker::scope(worker.clone(), index, async move { worker.serve().await }));
    })?;
    Ok(Pool(Arc::new(Workers {
        queue: queue.expect("at least one worker"),
        tasks: AsyncMutex::new(tasks),
    })))
}

pub async fn rv_pool_size(pool: Pool) -> u64 {
    state::rv_pool_size(pool.0.queue.workers.clone())
}

pub async fn rv_worker_index(pool: Pool) -> Option<u64> {
    pool.0.queue.current()
}

// Hold one join lock through the whole drain. If the caller drops this
// future, a subsequent close can acquire it and finish draining the set.
struct Drain<'a> {
    pool: &'a Workers,
    tasks: Option<MutexGuard<'a, Jobs<()>>>,
}

impl rustv_std::RvAction<(bool,), Option<bool>> for Drain<'_> {
    async fn rv_invoke(&mut self, (stop,): (bool,)) -> Option<bool> {
        if stop {
            let queue = &self.pool.queue;
            queue.waiting.lock().unwrap().closed = true;
            queue.slots.close();
            queue.available.close();
            self.tasks = Some(self.pool.tasks.lock().await);
        }
        self.tasks.as_mut().expect("join lock").join_next().await.map(|job| job.is_ok())
    }
}

pub async fn rv_close_pool(pool: Pool) -> Result<(), String> {
    let worker = pool.0.queue.current().is_some();
    super::task::policy::rv_close_pool(worker, Drain { pool: &pool.0, tasks: None }).await
}

// One body owns a scope. Copies can submit while it is open, but do not
// extend its lifetime. Keep results in order without serializing execution.
struct State<T> {
    status: state::rv__ScopeStatus,
    output: Vec<Option<T>>,
}

impl<T> State<T> {
    // Move any failure string into the transition under the existing lock.
    // A long error must not be copied for every cancelled job.
    fn update(
        &mut self,
        apply: impl FnOnce(state::rv__ScopeStatus) -> (state::rv__ScopeStatus, bool),
    ) -> bool {
        let old = std::mem::replace(&mut self.status, state::rv__scope_new());
        let (status, notify) = apply(old);
        self.status = status;
        notify
    }
}

pub struct Batch<T> {
    state: Mutex<State<T>>,
    queue: Arc<Queue>,
    stop: Arc<Cancellation>,
    sealed: Cancellation,
    drained: Semaphore,
}

pub type Scope<T> = Arc<Batch<T>>;

impl<T> Batch<T> {
    fn fail(&self, error: String) {
        {
            let mut state = self.state.lock().unwrap();
            if !state.update(|old| state::rv__scope_end(old, Some(error))) {
                return;
            }
        }
        self.sealed.cancel();
        self.stop.cancel();
        self.queue.discard(&self.stop);
    }

    async fn join(&self) -> Result<RvList<T>, String> {
        self.state.lock().unwrap().update(|old| state::rv__scope_end(old, None));
        self.sealed.cancel();
        while self.state.lock().unwrap().status.p_pending != 0 {
            self.drained.enter().await;
        }
        let (error, items) = {
            let mut state = self.state.lock().unwrap();
            (state.status.p_error.take(), std::mem::take(&mut state.output))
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

// Poll in the caller's task. The body may borrow its caller, and a
// losing stop race must drop all of the body's outstanding work here.
async fn guarded<T>(
    work: impl Future<Output = Result<T, String>>,
    child: bool,
) -> Result<T, String> {
    let mut work = std::pin::pin!(work);
    poll_fn(|cx| {
        std::panic::catch_unwind(AssertUnwindSafe(|| work.as_mut().poll(cx)))
            .unwrap_or_else(|_| Poll::Ready(Err(state::rv__scope_panic(child))))
    })
    .await
}

pub async fn rv_scope<T>(
    pool: Pool,
    body: impl AsyncFnOnce(Scope<T>) -> Result<(), String>,
) -> Result<RvList<T>, String> {
    let queue = &pool.0.queue;
    let status = state::rv_scope(
        queue.current().is_some(),
        queue.waiting.lock().unwrap().closed,
    )?;
    let scope = Arc::new(Batch {
        state: Mutex::new(State {
            status,
            output: Vec::new(),
        }),
        queue: queue.clone(),
        stop: Arc::new(Cancellation::new()),
        sealed: Cancellation::new(),
        drained: Semaphore::empty(1),
    });
    let mut owner = Owner(Some(scope.clone()));
    // A failed child can interrupt a body blocked on another child.
    if let Some(Err(error)) = until(&scope.stop, guarded(body(scope.clone()), false)).await {
        scope.fail(error);
    }
    let result = scope.join().await;
    owner.0 = None;
    result
}

struct Child<T>(Scope<T>);

impl<T> Drop for Child<T> {
    fn drop(&mut self) {
        let mut state = self.0.state.lock().unwrap();
        let drained = state.update(state::rv__scope_complete);
        drop(state);
        if drained {
            self.0.drained.release();
        }
    }
}

impl<T> Child<T> {
    async fn run(self, index: usize, work: impl Future<Output = Result<T, String>>) {
        let scope = &self.0;
        if let Some(result) = until(&scope.stop, guarded(work, true)).await {
            match result {
                Ok(value) => scope.state.lock().unwrap().output[index] = Some(value),
                Err(error) => scope.fail(error),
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
    {
        let state = scope.state.lock().unwrap();
        state::rv_fork(
            queue.current().is_some(),
            false,
            state.status.p_sealed,
            state.status.p_pending,
        )?;
    }
    let slot = until(&scope.sealed, queue.slots.clone().acquire_owned())
        .await
        .ok_or_else(state::rv__scope_closed)?
        .ok_or_else(state::rv__pool_closed)?;
    let work = function(value);
    // Sealing and shutdown race with an awaited permit. Recheck both
    // under the locks that linearize admission before committing the job.
    let mut waiting = queue.waiting.lock().unwrap();
    let mut state = scope.state.lock().unwrap();
    let status = &mut state.status;
    status.p_pending = state::rv_fork(false, waiting.closed, status.p_sealed, status.p_pending)?;
    let index = state.output.len();
    state.output.push(None);
    waiting.jobs.post(Job {
        family: scope.stop.clone(),
        work: Box::pin(rustv_std::trace::child(Child(scope.clone()).run(index, work))),
        slot,
    });
    drop(state);
    drop(waiting);
    queue.available.release();
    Ok(())
}

#[cfg(test)]
mod tests {
    include!("../tests/unit/task_queue.rs");
}
