// SPDX-License-Identifier: GPL-3.0-only
use std::{
    future::Future,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc,
    },
    task::{Context, Wake},
    time::Duration,
};
use tokio::runtime::{Builder, Runtime};

const LIMIT: Duration = Duration::from_secs(15);

fn runtime() -> Runtime {
    Builder::new_current_thread().enable_all().build().unwrap()
}

fn poll<F: Future>(job: std::pin::Pin<&mut F>, wake: &Waker) -> Poll<F::Output> {
    job.poll(&mut Context::from_waker(wake))
}

#[test]
fn a_saturated_thread_takes_queued_jobs_in_order_even_after_detach() {
    let rt = runtime();
    let _enter = rt.enter();
    let pool = Pool::new(1);
    let (send, recv) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let ready = send.clone();
    pool.submit(Box::new(move || {
        ready.send((0, std::thread::current().id())).unwrap();
        wait.recv_timeout(LIMIT).unwrap();
    }));
    let (_, worker) = recv.recv_timeout(LIMIT).unwrap();
    for id in 1..=128 {
        let sent = send.clone();
        let mut reply = Box::pin(execute(Some(pool.clone()), move || {
            sent.send((id, std::thread::current().id())).unwrap();
        }));
        assert!(poll(reply.as_mut(), Waker::noop()).is_pending());
        drop(reply);
    }
    {
        let state = pool.queue.lock().unwrap();
        assert_eq!((state.busy, state.waiting.len()), (1, 128));
    }
    release.send(()).unwrap();
    for id in 1..=128 {
        assert_eq!(recv.recv_timeout(LIMIT).unwrap(), (id, worker));
    }
    drop(_enter);
    drop(rt);
    assert_eq!(pool.queue.lock().unwrap().busy, 0);
}

struct CheckWake {
    hits: AtomicUsize,
    reply: std::sync::Weak<Mutex<Reply<usize>>>,
}
impl Wake for CheckWake {
    fn wake(self: Arc<Self>) {
        assert!(self.reply.upgrade().unwrap().try_lock().is_ok());
        self.hits.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn only_the_last_registered_waker_runs_and_the_result_moves_once() {
    let reply = Arc::new(Mutex::new(Reply::Pending(None)));
    let make = || {
        Arc::new(CheckWake {
            hits: AtomicUsize::new(0),
            reply: Arc::downgrade(&reply),
        })
    };
    let (first, last) = (make(), make());
    let mut result = Box::pin(receive(reply.clone()));
    for task in [&first, &last] {
        assert!(poll(result.as_mut(), &Waker::from(task.clone())).is_pending());
    }
    drop(Return {
        reply,
        output: Some(Ok(41)),
    });
    assert_eq!(first.hits.load(Ordering::SeqCst), 0);
    assert_eq!(last.hits.load(Ordering::SeqCst), 1);
    assert_eq!(poll(result.as_mut(), Waker::noop()), Poll::Ready(41));
}

#[test]
fn a_panic_reaches_the_caller_without_poisoning_the_worker() {
    let rt = runtime();
    let pool = Pool::new(1);
    let panic = catch_unwind(AssertUnwindSafe(|| {
        rt.block_on(execute(Some(pool.clone()), || std::panic::panic_any(73u32)));
    }));
    assert_eq!(panic.unwrap_err().downcast_ref::<u32>(), Some(&73));
    struct Unique(u64);
    let last = rt.block_on(execute(Some(pool), || Unique(29)));
    assert_eq!(last.0, 29);
}

#[test]
fn losing_the_last_reservation_releases_every_pending_job_outside_the_lock() {
    struct CheckDrop(Arc<Pool>, mpsc::Sender<()>);
    impl Drop for CheckDrop {
        fn drop(&mut self) {
            assert!(self.0.queue.try_lock().is_ok());
            self.1.send(()).unwrap();
        }
    }
    let pool = Pool::new(2);
    pool.queue.lock().unwrap().busy = 2;
    let (sent, recv) = mpsc::channel();
    let held = CheckDrop(pool.clone(), sent);
    pool.submit(Box::new(move || drop(held)));
    let mut queued = Box::pin(execute(Some(pool.clone()), || 3));
    assert!(poll(queued.as_mut(), Waker::noop()).is_pending());
    drop(Driver(Some(pool.clone())));
    assert_eq!(pool.queue.lock().unwrap().waiting.len(), 2);
    drop(Driver(Some(pool.clone())));
    recv.recv_timeout(LIMIT).unwrap();
    assert!(catch_unwind(AssertUnwindSafe(|| poll(queued.as_mut(), Waker::noop()))).is_err());
    let state = pool.queue.lock().unwrap();
    assert_eq!((state.busy, state.waiting.len()), (0, 0));
}

#[test]
fn a_stopped_host_discards_a_launch_without_leaking_its_reservation() {
    let rt = runtime();
    let handle = rt.handle().clone();
    drop(rt);
    let _scope = handle.enter();
    let pool = Pool::new(1);
    for choice in [None, Some(pool.clone())] {
        let mut job = Box::pin(execute(choice, || 1));
        assert!(catch_unwind(AssertUnwindSafe(|| poll(job.as_mut(), Waker::noop()))).is_err());
    }
    assert_eq!(pool.queue.lock().unwrap().busy, 0);
}

#[test]
fn a_foreign_paused_runtime_owns_its_threads_and_clock() {
    let rt = Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    rt.block_on(async {
        assert!(shared().is_none());
        let before = tokio::time::Instant::now();
        let id = tokio::runtime::Handle::current().id();
        let owner = std::pin::pin!(execute(shared(), || {
            std::thread::sleep(Duration::from_millis(15));
            tokio::runtime::Handle::current().id()
        }))
        .await;
        assert_eq!(owner, id);
        assert_eq!(tokio::time::Instant::now(), before);
    });
}

#[test]
fn concurrent_submissions_cannot_race_the_last_retirement() {
    let rt = runtime();
    let pool = Pool::new(3);
    let (sent, recv) = mpsc::channel();
    std::thread::scope(|scope| {
        for worker in 0..8 {
            let ref_pool = &pool;
            let host = rt.handle();
            let tx = sent.clone();
            scope.spawn(move || {
                let _enter = host.enter();
                for i in 0..250 {
                    let done = tx.clone();
                    ref_pool.submit(Box::new(move || done.send(worker * 250 + i).unwrap()));
                }
            });
        }
    });
    drop(sent);
    let mut seen = Vec::new();
    for _ in 0..2000 {
        seen.push(recv.recv_timeout(LIMIT).unwrap());
    }
    seen.sort_unstable();
    assert_eq!(seen, (0..2000).collect::<Vec<_>>());
    drop(rt);
    assert_eq!(pool.queue.lock().unwrap().busy, 0);
}
