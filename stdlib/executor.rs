use std::sync::OnceLock;

#[allow(unused, nonstandard_style)]
mod blocking_policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/blocking_jobs.rs"));
}

mod blocking {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_blocking.rs"));

    #[cfg(all(test, feature = "shared-runtime"))]
    mod tests {
        use super::*;
        include!("tests/unit/blocking.rs");
    }
}

#[allow(unused, nonstandard_style)]
mod timer_policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/timer_queue.rs"));
}

mod timers {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_timers.rs"));

    #[cfg(test)]
    mod tests {
        include!("tests/unit/timers.rs");
    }
}

#[doc(hidden)]
#[cfg(feature = "shared-runtime")]
pub use timers::{sleep_for, sleep_until};

#[doc(hidden)]
pub mod budget {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_budget.rs"));

    #[cfg(test)]
    mod tests {
        include!("tests/unit/budget.rs");
    }
}

mod serial_driver {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_serial.rs"));

    #[cfg(test)]
    mod tests {
        include!("tests/unit/serial.rs");
    }
}

#[cfg(feature = "shared-runtime")]
static EXECUTOR: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

fn thread_count() -> u64 {
    let available = thread::available_parallelism().ok().map(|n| n.get() as u64);
    blocking_policy::rv__execution_threads(available)
}

#[cfg(feature = "shared-runtime")]
pub fn block_on<F: Future>(future: F) -> F::Output {
    EXECUTOR
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(thread_count() as usize)
                .max_blocking_threads(blocking_policy::rv__blocking_limit() as usize)
                .enable_all()
                .build()
                .expect("create RustV runtime")
        })
        .block_on(future)
}

#[cfg(not(feature = "shared-runtime"))]
pub fn block_on<F: Future>(future: F) -> F::Output {
    children::drive(future)
}

pub async fn worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    if serial_driver::active() {
        return work();
    }
    #[cfg(feature = "shared-runtime")]
    if !children::active() {
        return blocking::execute(blocking::shared(), work).await;
    }
    let _waiting = test_clock::local::hold();
    static IO: OnceLock<Arc<blocking::Pool>> = OnceLock::new();
    let pool = IO.get_or_init(|| {
        blocking::Pool::standalone(blocking_policy::rv__blocking_limit(), "rustv-io")
    });
    blocking::dispatch(|job| pool.submit(job), true, work).await
}

#[allow(unused, nonstandard_style)]
mod child_policy {
    use crate::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/child_jobs.rs"));
}

#[allow(unused, nonstandard_style)]
mod ready_policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/ready_tasks.rs"));
}

mod children {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_children.rs"));

    #[cfg(test)]
    mod tests {
        include!("tests/unit/children.rs");
    }
}

// Run a borrowing callback directly on RustV's scheduler, including
// when the containing library was built with Rust host support.
#[doc(hidden)]
pub use children::drive as block_on_native;

pub use children::{join_tasks, ChildTask};
#[doc(hidden)]
pub use children::{launch_job, launch_service, Job, JobAbort, JobError};

pub async fn rv_sleep(ms: u64) {
    let _wait = trace::waiting("sleep", || None);
    let duration = Duration::from_millis(ms);
    if serial_driver::active() {
        thread::sleep(duration);
        return;
    }
    #[cfg(feature = "shared-runtime")]
    if !children::active() {
        return sleep_for(duration).await;
    }
    timers::standalone(duration).await;
}
pub async fn rv_print(text: String) {
    worker(move || println!("{text}")).await;
}

pub fn run_app(
    main: std::pin::Pin<Box<dyn Future<Output = std::process::ExitCode>>>,
) -> std::process::ExitCode {
    block_on(main)
}
