struct Notify(thread::Thread);
impl Wake for Notify {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
    fn wake_by_ref(self: &Arc<Self>) {
        self.0.unpark();
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let waker = Waker::from(Arc::new(Notify(thread::current())));
    let mut cx = Context::from_waker(&waker);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut cx) {
            return value;
        }
        thread::park();
    }
}

async fn worker<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let state = Arc::new(Mutex::new(None));
    let mut work = Some(work);
    std::future::poll_fn(move |cx| {
        let mut result = state.lock().unwrap();
        if let Some(value) = result.take() {
            return Poll::Ready(match value {
                Ok(v) => v,
                Err(e) => std::panic::resume_unwind(e),
            });
        }
        if let Some(work) = work.take() {
            let output = Arc::clone(&state);
            let wake = cx.waker().clone();
            thread::spawn(move || {
                let value = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
                *output.lock().unwrap() = Some(value);
                wake.wake();
            });
        }
        Poll::Pending
    })
    .await
}

async fn rv_sleep(ms: u64) {
    worker(move || thread::sleep(Duration::from_millis(ms))).await;
}
async fn rv_print(text: String) {
    worker(move || println!("{}", text)).await;
}

async fn join_tasks(tasks: Vec<thread::JoinHandle<()>>) {
    if tasks.is_empty() {
        return;
    }
    worker(move || {
        let mut failure = None;
        for task in tasks {
            if let Err(error) = task.join() {
                failure = Some(error);
            }
        }
        if let Some(error) = failure {
            std::panic::resume_unwind(error);
        }
    })
    .await;
}
