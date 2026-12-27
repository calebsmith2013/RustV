// SPDX-License-Identifier: GPL-3.0-only
use super::{join_tasks, schedule};
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
use tokio::runtime::Builder;

// Use one runtime thread so all five children are still unpolled when the
// parent first suspends. No timer or thread timing determines the result.
#[test]
fn abandoning_join_aborts_the_current_child_and_unvisited_tail() {
    struct Probe(Arc<AtomicUsize>);
    impl Drop for Probe {
        fn drop(&mut self) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let released = Arc::new(AtomicUsize::new(0));
            let mut tasks = Vec::new();
            for _ in 0..5 {
                let probe = Probe(released.clone());
                tasks.push(schedule(Box::pin(async move {
                    let _probe = probe;
                    std::future::pending::<()>().await;
                })));
            }
            let mut joining = Box::pin(join_tasks(tasks));
            std::future::poll_fn(|cx| {
                use std::future::Future;
                assert!(joining.as_mut().poll(cx).is_pending());
                std::task::Poll::Ready(())
            })
            .await;
            drop(joining);
            for _ in 0..10 {
                tokio::task::yield_now().await;
                if released.load(Ordering::SeqCst) == 5 {
                    break;
                }
            }
            assert_eq!(released.load(Ordering::SeqCst), 5);
        });
}

#[test]
fn a_failure_still_joins_later_children() {
    Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let count = Arc::new(AtomicUsize::new(0));
            let completed = count.clone();
            let first = schedule(Box::pin(async {
                panic!("first child");
            }));
            let last = schedule(Box::pin(async move {
                tokio::task::yield_now().await;
                completed.store(1, Ordering::SeqCst);
            }));
            let error = tokio::spawn(join_tasks(vec![first, last]))
                .await
                .unwrap_err();
            assert!(error.is_panic());
            let message = error.into_panic().downcast::<String>().unwrap();
            assert!(message.starts_with("child task failed: "), "{message}");
            assert!(message.contains("first child"), "{message}");
            assert_eq!(count.load(Ordering::SeqCst), 1);
        });
}
