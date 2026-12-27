// SPDX-License-Identifier: GPL-3.0-only
//! The RustV snapshot policy supplies byte budgets, buffering and save order.
//! Keep the codec and open handles on the worker to avoid copying large inputs.
#[cfg(not(feature = "serde-records"))]
use crate::json::record::{Pack as Encode, Unpack as Decode};
use rustv_std::{prelude::TaskFuture, worker};
#[cfg(feature = "serde-records")]
use serde::{de::DeserializeOwned as Decode, Serialize as Encode};
use std::{
    fs::File,
    io::{self, BufRead, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

include!(concat!(env!("RUSTV_CORE_DIR"), "/json_snapshot.rs"));

struct Bounded<R> {
    source: R,
    left: u64,
}

impl<R: Read> Read for Bounded<R> {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        let max = rustv::rv__read_size(self.left, dest.len() as u64) as usize;
        if max == 0 {
            return Ok(0);
        }
        let n = self.source.read(&mut dest[..max])?;
        self.left = rustv::rv__charge(self.left, n as u64, true).map_err(io::Error::other)?;
        Ok(n)
    }
}

impl<W: Write> Write for Bounded<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        let remaining =
            rustv::rv__charge(self.left, data.len() as u64, false).map_err(io::Error::other)?;
        let n = self.source.write(data)?;
        self.left = remaining + (data.len() - n) as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.source.flush()
    }
}

fn open(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    { rustv_std::unix::open_sample(path) }
    #[cfg(not(unix))]
    { File::open(path) }
}

// Keep the Zstandard codec out of generated record code. Each caller
// supplies only its serializer or visitor.
#[inline(never)]
fn read_snapshot(
    path: &Path,
    max_bytes: u64,
    max_decoded: u64,
    deserialize: &mut dyn FnMut(&mut dyn BufRead) -> Result<(), String>,
) -> Result<(), String> {
    let file = open(path).map_err(|e| e.to_string())?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    rustv::rv_read_zstd(
        meta.is_file(),
        meta.len(),
        max_bytes,
        max_decoded,
        |limits, log| {
            let compressed = Bounded {
                source: &file,
                left: limits.p_compressed,
            };
            let decoder = crate::zstandard::Decoder::new(compressed, log);
            let decoded = Bounded {
                source: decoder,
                left: limits.p_decoded,
            };
            deserialize(&mut BufReader::with_capacity(
                limits.p_buffer as usize,
                decoded,
            ))
        },
    )
}

pub fn rv_read_zstd<T: Decode + Send + 'static>(
    path: PathBuf,
    max_bytes: u64,
    max_decoded: u64,
) -> TaskFuture<Result<T, String>> {
    Box::pin(worker(move || {
        let mut result = None;
        read_snapshot(&path, max_bytes, max_decoded, &mut |source| {
            result = Some(crate::json::read_pages(source)?);
            Ok(())
        })?;
        Ok(result.expect("successful JSON snapshot read"))
    }))
}

#[inline(never)]
fn write_snapshot(
    path: &Path,
    max_bytes: u64,
    max_decoded: u64,
    serialize: &mut dyn FnMut(&mut dyn Write) -> Result<(), String>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let tmp = super::output_file::temporary(parent, 0o600).map_err(|e| e.to_string())?;
    rustv::rv_store_zstd(
        max_bytes,
        max_decoded,
        |limits, level| {
            let compressed = Bounded {
                source: tmp.as_file(),
                left: limits.p_compressed,
            };
            let encoder =
                crate::zstandard::Encoder::new(compressed, level).map_err(|e| e.to_string())?;
            let output = Bounded {
                source: encoder,
                left: limits.p_decoded,
            };
            let mut buffer = BufWriter::with_capacity(limits.p_buffer as usize, output);
            serialize(&mut buffer)?;
            let frame = buffer.into_inner().map_err(|e| e.to_string())?;
            frame.source.finish().map_err(|e| e.to_string())?;
            Ok(())
        },
        || tmp.as_file().sync_all().map_err(|e| e.to_string()),
    )?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn rv_store_zstd<T: Encode + Send + 'static>(
    path: PathBuf,
    value: T,
    max_bytes: u64,
    max_decoded: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        write_snapshot(&path, max_bytes, max_decoded, &mut |target| {
            crate::json::write_message(target, &value)
        })
    }))
}
