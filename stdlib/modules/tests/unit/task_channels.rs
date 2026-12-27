// SPDX-License-Identifier: GPL-3.0-only
use super::task::{rv_channel_of, rv_close, rv_receive, rv_send};
use std::{future::pending, process::ExitCode, time::Duration};
use super::task_buffer::{channel as signal, error::TryRecvError, Sender};

struct Capture(Sender<()>);

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.0.try_send(());
    }
}

async fn lifetime(explicit: bool) {
    let channel = rv_channel_of::<u64>(1).await.unwrap();
    let (started, mut ready) = signal(1);
    let (release, mut finished) = signal(1);
    let guard = Capture(release);
    let sender = channel.p_sender;
    let first = channel.p_receiver.producing(Box::pin(async move {
        rv_send(sender.clone(), 42).await.unwrap();
        started.try_send(()).unwrap();
        // Space is unavailable. Even if closing wakes the blocked send,
        // this producer will only finish when its receiver aborts it.
        let _ = rv_send(sender, 73).await;
        pending::<()>().await;
        drop(guard);
    }));
    let last = first.clone();
    drop(first);
    ready.recv().await.unwrap();
    assert!(matches!(
        finished.try_recv(),
        Err(TryRecvError::Empty)
    ));
    if explicit {
        rv_close(last.clone()).await;
        rv_close(last.clone()).await;
        finished.recv().await.unwrap();
        assert_eq!(rv_receive(last.clone()).await, Some(42));
        assert_eq!(rv_receive(last).await, None);
    } else {
        drop(last);
        finished.recv().await.unwrap();
    }
}

#[test]
fn standalone_streams_release_on_close_and_on_last_drop() {
    let code = rustv_std::prelude::parallel::run_app(Box::pin(async {
        lifetime(false).await;
        lifetime(true).await;
        ExitCode::SUCCESS
    }));
    assert_eq!(code, ExitCode::SUCCESS);
}

#[test]
fn shared_streams_release_on_close_and_on_last_drop() {
    rustv_std::block_on(async {
        crate::task_clock::timeout(Duration::from_secs(20), async {
            lifetime(false).await;
            lifetime(true).await;
        })
        .await
        .unwrap();
    });
}

// Cancellation before the first poll needs a single driver. A worker
// pool can start the producer on another thread before the drop.
async fn before_first_poll() {
    let queue = rv_channel_of::<u32>(1).await.unwrap();
    let (release, mut finished) = signal(1);
    let capture = Capture(release);
    let (started, mut check) = signal(1);
    let receiver = queue.p_receiver.producing(Box::pin(async move {
        started.try_send(()).unwrap();
        drop(capture);
    }));
    drop(receiver);
    finished.recv().await.unwrap();
    assert!(check.recv().await.is_none());
}

#[test]
fn paused_streams_release_even_before_the_first_poll() {
    crate::task_clock_tests::run(async {
        crate::task_clock::timeout(Duration::from_secs(20), before_first_poll()).await.unwrap();
    });
}

// The optional Rust data host also exposes a current-thread executor.
#[cfg(feature = "portable-data")]
#[test]
fn hosted_streams_release_even_before_the_first_poll() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        crate::task_clock::timeout(Duration::from_secs(20), before_first_poll()).await.unwrap();
    });
}
