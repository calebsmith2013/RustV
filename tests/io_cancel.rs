// SPDX-License-Identifier: GPL-3.0-only
//! Cancel after the callback has obtained a handle. Copies must expire and
//! the staged output must be removed even if the caller keeps the copy.
use rustv_modules::io;
use std::cell::RefCell;
use std::future::{pending, poll_fn, Future};
use std::path::PathBuf;
use std::sync::Arc;
use std::task::Poll;

async fn cancel_after<T>(
    slot: &RefCell<Option<T>>,
    operation: impl Future<Output = Result<(), String>>,
) -> T {
    let mut future = Box::pin(operation);
    poll_fn(|cx| {
        assert!(future.as_mut().poll(cx).is_pending());
        if slot.borrow().is_some() {
            Poll::Ready(())
        } else {
            Poll::Pending
        }
    })
    .await;
    drop(future);
    slot.take().unwrap()
}

fn main() {
    let file = PathBuf::from("protected");
    rustv_std::block_on(async {
        let input = RefCell::new(None);
        let reader = cancel_after(
            &input,
            io::rv_with_reader(file.clone(), async |r| {
                input.replace(Some(r));
                pending().await
            }),
        )
        .await;
        assert!(io::rv_read_byte(reader).await.is_err());
        let output = RefCell::new(None);
        let writer = cancel_after(
            &output,
            io::rv_with_writer(file.clone(), async |w| {
                io::rv_write(w.clone(), Arc::from(&b"hidden"[..])).await?;
                output.replace(Some(w));
                pending().await
            }),
        )
        .await;
        assert!(io::rv_write(writer.clone(), Arc::from(&b"late"[..]))
            .await
            .is_err());
        assert!(io::rv_commit(writer).await.is_err());
    });
    assert_eq!(std::fs::read(file).unwrap(), b"original");
}
