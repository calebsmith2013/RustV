// SPDX-License-Identifier: GPL-3.0-only
use super::task::{rv_channel_of, rv_close, rv_receive, rv_send};
use std::{future::pending, process::ExitCode, time::Duration};
use tokio::sync::oneshot;

struct Capture(Option<oneshot::Sender<()>>);

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.0.take().unwrap().send(());
    }
}

async fn lifetime(explicit: bool) {
    let channel = rv_channel_of::<u64>(1).await.unwrap();
    let (started, ready) = oneshot::channel();
    let (release, mut finished) = oneshot::channel();
    let guard = Capture(Some(release));
    let sender = channel.p_sender;
    let first = channel.p_receiver.producing(Box::pin(async move {
        rv_send(sender.clone(), 42).await.unwrap();
        started.send(()).unwrap();
        // Space is unavailable. Even if closing wakes the blocked send,
        // this producer will only finish when its receiver aborts it.
        let _ = rv_send(sender, 73).await;
        pending::<()>().await;
        drop(guard);
    }));
    let last = first.clone();
    drop(first);
    ready.await.unwrap();
    assert!(matches!(
        finished.try_recv(),
        Err(oneshot::error::TryRecvError::Empty)
    ));
    if explicit {
        rv_close(last.clone()).await;
        rv_close(last.clone()).await;
        finished.await.unwrap();
        assert_eq!(rv_receive(last.clone()).await, Some(42));
        assert_eq!(rv_receive(last).await, None);
    } else {
        drop(last);
        finished.await.unwrap();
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
fn hosted_streams_release_even_before_the_first_poll() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    rt.block_on(async {
        tokio::time::timeout(Duration::from_secs(20), async {
            lifetime(false).await;
            lifetime(true).await;
            let queue = rv_channel_of::<u32>(1).await.unwrap();
            let (release, finished) = oneshot::channel();
            let capture = Capture(Some(release));
            let (started, check) = oneshot::channel();
            let receiver = queue.p_receiver.producing(Box::pin(async move {
                started.send(()).unwrap();
                drop(capture);
            }));
            drop(receiver);
            finished.await.unwrap();
            assert!(check.await.is_err());
        })
        .await
        .unwrap();
    });
}
