// SPDX-License-Identifier: GPL-3.0-only
//! Launch a background producer on the runtime. RustV owns its loop,
//! message ordering, buffer limits and termination conditions.
#[allow(unused, nonstandard_style)]
mod stream {
    use super::host;
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/fs_stream.rs"));
}

pub use stream::{rv_chunks, rv_lines};

mod host {
    use super::stream;
    use crate::{io, task::{Channel, Receiver, Sender}};
    use std::sync::Arc;

    pub(super) async fn rv_closed<T>(sender: Sender<T>) -> bool {
        sender.is_closed()
    }

    // There is no reader to resume after a terminal error. Return as soon
    // as the bound is exceeded, even on a pipe with no line ending yet.
    pub(super) async fn rv_line(input: io::Reader, limit: u64) -> Result<Option<String>, String> {
        rustv_std::worker(move || {
            input.with_reader(|file| io::bounded_line(file, limit as usize, false))
        })
        .await
    }

    pub(super) async fn rv_start_lines(
        input: io::Reader,
        limit: u64,
        queue: Channel<Result<String, String>>,
    ) -> Receiver<Result<String, String>> {
        let work = stream::rv__lines(input, limit, queue.p_sender);
        queue.p_receiver.producing(Box::pin(work))
    }

    pub(super) async fn rv_start_chunks(
        input: io::Reader,
        limit: u64,
        queue: Channel<Result<Arc<[u8]>, String>>,
    ) -> Receiver<Result<Arc<[u8]>, String>> {
        let work = stream::rv__chunks(input, limit, queue.p_sender);
        queue.p_receiver.producing(Box::pin(work))
    }
}
