// SPDX-License-Identifier: GPL-3.0-only
//! Atomic, bounded zstd-compressed JSON records.
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    fs::File,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};

struct Bounded<R> {
    source: R,
    left: u64,
}
impl<R: Read> Read for Bounded<R> {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        if dest.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            return if self.source.read(&mut [0])? == 0 {
                Ok(0)
            } else {
                Err(io::Error::other(
                    "decoded JSON snapshot exceeds its size limit",
                ))
            };
        }
        let max = dest
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let n = self.source.read(&mut dest[..max])?;
        self.left -= n as u64;
        Ok(n)
    }
}
impl<W: Write> Write for Bounded<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.len() as u64 > self.left {
            return Err(io::Error::other("JSON snapshot exceeds its size limit"));
        }
        let n = self.source.write(data)?;
        self.left -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.source.flush()
    }
}

fn open_regular(path: &Path, max: u64) -> io::Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(
            (rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32,
        );
    }
    let file = options.open(path)?;
    let m = file.metadata()?;
    if !m.is_file() || m.len() > max {
        return Err(io::Error::other(
            "expected a regular JSON snapshot within its compressed size limit",
        ));
    }
    Ok(file)
}

// Keep the native decoder and encoder in the SDK. Callers instantiate serde
// for their own RustV record types and exchange buffered bytes across the ABI.
#[inline(never)]
fn snapshot_decoder(path: &Path, max_bytes: u64, max_decoded: u64) -> io::Result<Box<dyn Read>> {
    let compressed = Bounded {
        source: open_regular(path, max_bytes)?,
        left: max_bytes,
    };
    let mut decoder = zstd::Decoder::new(compressed)?;
    decoder.window_log_max(27)?;
    Ok(Box::new(Bounded {
        source: decoder,
        left: max_decoded,
    }))
}

pub fn rv_read_zstd<T: serde::de::DeserializeOwned + Send + 'static>(
    path: PathBuf,
    max_bytes: u64,
    max_decoded: u64,
) -> TaskFuture<Result<T, String>> {
    Box::pin(worker(move || {
        let decoded = snapshot_decoder(&path, max_bytes, max_decoded).map_err(|e| e.to_string())?;
        serde_json::from_reader(BufReader::with_capacity(65536, decoded)).map_err(|e| e.to_string())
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
    let compressed = Bounded {
        source: tmp,
        left: max_bytes,
    };
    let encoder = zstd::Encoder::new(compressed, 1).map_err(|e| e.to_string())?;
    let mut output = Bounded {
        source: encoder,
        left: max_decoded,
    };
    serialize(&mut output)?;
    let tmp = output.source.finish().map_err(|e| e.to_string())?.source;
    tmp.as_file().sync_all().map_err(|e| e.to_string())?;
    tmp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

pub fn rv_store_zstd<T: serde::Serialize + Send + 'static>(
    path: PathBuf,
    value: T,
    max_bytes: u64,
    max_decoded: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        write_snapshot(&path, max_bytes, max_decoded, &mut |target| {
            let mut buffer = io::BufWriter::with_capacity(65536, target);
            serde_json::to_writer(&mut buffer, &value).map_err(|e| e.to_string())?;
            buffer.into_inner().map_err(|e| e.to_string())?;
            Ok(())
        })
    }))
}
