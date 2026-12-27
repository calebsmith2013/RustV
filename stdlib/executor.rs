use std::sync::OnceLock;
use tokio::task::JoinHandle;

#[allow(unused, nonstandard_style)]
mod blocking_policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/blocking_jobs.rs"));
}

mod blocking {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_blocking.rs"));

    #[cfg(test)]
    mod tests {
        use super::*;
        include!("tests/unit/blocking.rs");
    }
}

static EXECUTOR: OnceLock<tokio::runtime::Runtime> = OnceLock::new();

pub fn block_on<F: Future>(future: F) -> F::Output {
    EXECUTOR
        .get_or_init(|| {
            let available = thread::available_parallelism().ok().map(|n| n.get() as u64);
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(blocking_policy::rv__execution_threads(available) as usize)
                .max_blocking_threads(blocking_policy::rv__blocking_limit() as usize)
                .enable_all()
                .build()
                .expect("create RustV runtime")
        })
        .block_on(future)
}

pub async fn worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    blocking::execute(blocking::shared(), work).await
}

/// A plain Tokio handle detaches its task on drop. Keep the guard alive
/// during the parent's work and while awaiting each child in join_tasks.
pub struct ChildTask(JoinHandle<()>);

impl Drop for ChildTask {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub async fn join_tasks(tasks: Vec<ChildTask>) {
    let mut failure = None;
    for mut task in tasks {
        let _wait = trace::waiting("join children", || None);
        if let Err(err) = (&mut task.0).await {
            failure = Some(err);
        }
    }
    if let Some(err) = failure {
        panic!("child task failed: {err}");
    }
}
pub async fn rv_sleep(ms: u64) {
    let _wait = trace::waiting("sleep", || None);
    tokio::time::sleep(Duration::from_millis(ms)).await;
}
pub async fn rv_print(text: String) {
    worker(move || println!("{text}")).await;
}

pub fn run_app(
    main: std::pin::Pin<Box<dyn Future<Output = std::process::ExitCode>>>,
) -> std::process::ExitCode {
    block_on(main)
}
