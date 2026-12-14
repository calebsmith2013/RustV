// SPDX-License-Identifier: GPL-3.0-only
//! Feed a bounded task queue from a buffered file without holding a worker
//! while the consumer catches up. A terminal read error is the final message.
use super::{io as stream, task};
use rustv_std::worker;
use std::{
    io::{self, BufRead, Read},
    path::PathBuf,
    sync::Arc,
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;

async fn start<T: Send + 'static>(
    path: PathBuf,
    limit: u64,
    capacity: u64,
    next: fn(&mut dyn BufRead, usize) -> io::Result<Option<T>>,
) -> Result<task::Receiver<Result<T, String>>, String> {
    if !(1..=MAX_BYTES).contains(&limit) {
        return Err("stream size must be between 1 byte and 16 MiB".into());
    }
    let channel = task::rv_channel_of(capacity).await?;
    let input = stream::rv_open(path).await?;
    let sender = channel.p_sender;
    tokio::spawn(async move {
        while !sender.is_closed() {
            let reader = input.clone();
            let value = worker(move || reader.with_reader(|file| next(file, limit as usize))).await;
            match value {
                Ok(Some(item)) => {
                    if sender.send(Ok(item)).await.is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(error) => {
                    let _ = sender.send(Err(error)).await;
                    break;
                }
            }
        }
    });
    Ok(channel.p_receiver)
}

pub async fn rv_chunks(
    path: PathBuf,
    size: u64,
    capacity: u64,
) -> Result<task::Receiver<Result<Arc<[u8]>, String>>, String> {
    start(path, size, capacity, |file, limit| {
        let mut data = Vec::with_capacity(limit);
        let count = file.take(limit as u64).read_to_end(&mut data)?;
        Ok((count != 0).then(|| Arc::from(data)))
    })
    .await
}

pub async fn rv_lines(
    path: PathBuf,
    max_bytes: u64,
    capacity: u64,
) -> Result<task::Receiver<Result<String, String>>, String> {
    start(path, max_bytes, capacity, |file, limit| {
        let mut line = Vec::new();
        // A maximal line can still end in CRLF. Never buffer an entire
        // oversized line just to diagnose the limit violation.
        if file.take(limit as u64 + 2).read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        if line.last() == Some(&b'\n') {
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
        }
        if line.len() > limit {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("line exceeds {limit} bytes"),
            ));
        }
        String::from_utf8(line)
            .map(Some)
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    })
    .await
}
