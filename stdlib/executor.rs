use std::sync::OnceLock;
use tokio::task::JoinHandle;

pub fn block_on<F: Future>(future: F) -> F::Output {
    static EXECUTOR: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    EXECUTOR
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(
                    thread::available_parallelism()
                        .map_or(2, usize::from)
                        .min(8),
                )
                .max_blocking_threads(32)
                .enable_all()
                .build()
                .expect("create RustV runtime")
        })
        .block_on(future)
}

pub async fn worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    tokio::task::spawn_blocking(work)
        .await
        .expect("blocking task failed")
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
        if let Err(err) = (&mut task.0).await {
            failure = Some(err);
        }
    }
    if let Some(err) = failure {
        panic!("child task failed: {err}");
    }
}
pub async fn rv_sleep(ms: u64) {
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
