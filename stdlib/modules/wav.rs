// SPDX-License-Identifier: GPL-3.0-only
//! WAV files are processed on the blocking executor.
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::path::PathBuf;
use std::sync::Arc;

mod host {
    use std::fs::File;
    use std::io::{self, BufReader};
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    pub(crate) type Reader = Arc<Mutex<BufReader<File>>>;
    const SHORT: &str = "Failed to read enough bytes.";

    pub(super) fn rv_source(path: PathBuf) -> Result<Reader, String> {
        let file = File::open(path).map_err(|e| e.to_string())?;
        Ok(Arc::new(Mutex::new(BufReader::new(file))))
    }

    pub(super) fn rv_read(file: Reader, size: u64) -> Result<Arc<[u8]>, String> {
        let mut data = vec![0; size as usize];
        let mut input = file.lock().map_err(|e| e.to_string())?;
        crate::io::fill_input(&mut *input, &mut data, false).map_err(|e| match e.kind() {
            io::ErrorKind::UnexpectedEof => SHORT.to_owned(),
            _ => e.to_string(),
        })?;
        Ok(data.into())
    }

    pub(super) fn rv_skip(file: Reader, size: u64) -> Result<(), String> {
        let mut input = file.lock().map_err(|e| e.to_string())?;
        match crate::io::drain_input(&mut *input, size) {
            Ok(n) if n == size => Ok(()),
            Ok(_) => Err(SHORT.to_owned()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub(super) fn rv_zeroes(size: u64) -> Arc<[u8]> {
        vec![0; size as usize].into()
    }
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/wav.rs"));

pub fn rv_encode_pcm16(
    rate: u64,
    channels: u64,
    samples: RvList<f32>,
) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        rustv::rv_encode_pcm16(rate, channels, rustv::RvList::from_shared(samples.into_shared()))
    }))
}

pub type Info = rustv::rv_Info;

pub fn rv_info(path: PathBuf) -> TaskFuture<Result<Info, String>> {
    Box::pin(worker(move || rustv::rv_info(path)))
}

pub fn rv_read_pcm16(path: PathBuf) -> TaskFuture<Result<RvList<f32>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_pcm16(path).map(|samples| RvList::from_shared(samples.into_shared()))
    }))
}

/// Interleaved input shared with the native audio device adapter.
#[doc(hidden)]
pub struct Playback(rustv::rv__Playback);

impl Playback {
    pub fn open(path: PathBuf) -> Result<Self, String> {
        rustv::rv__playback(path).map(Self)
    }

    pub fn info(&self) -> Info {
        self.0.p_header.p_info
    }

    pub fn block(&mut self) -> Result<Vec<i16>, String> {
        if self.0.p_remaining == 0 {
            return Ok(Vec::new());
        }
        let block = rustv::rv__block(self.0.clone())?.into_vec();
        self.0.p_remaining -= block.len() as u64;
        Ok(block)
    }
}
