// SPDX-License-Identifier: GPL-3.0-only
//! Shared cursors for byte streams. All OS I/O and locks stay on workers.
//! Stdin already has a process-wide buffer, so never wrap it in a second one.
use super::handle::Handle;
use rustv_std::{prelude::TaskFuture, worker};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::Arc;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const CLOSED: &str = "input already closed";

#[derive(Clone)]
pub struct Reader(Option<Handle<BufReader<File>>>);

impl Reader {
    fn with_file<T>(
        &self,
        f: impl FnOnce(&mut BufReader<File>) -> io::Result<T>,
    ) -> Result<T, String> {
        let file = self
            .0
            .as_ref()
            .ok_or("standard input does not support absolute positioning")?;
        let state = file.state(CLOSED)?;
        let mut reader = state.lock().map_err(|e| e.to_string())?;
        f(reader.as_mut().ok_or(CLOSED)?).map_err(|e| e.to_string())
    }

    pub(crate) fn with_reader<T>(
        &self,
        f: impl FnOnce(&mut dyn BufRead) -> io::Result<T>,
    ) -> Result<T, String> {
        if self.0.is_some() {
            self.with_file(|reader| f(reader))
        } else {
            f(&mut io::stdin().lock()).map_err(|e| e.to_string())
        }
    }
}

pub async fn rv_stdin() -> Reader {
    Reader(None)
}

pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
    Box::pin(worker(move || {
        let file = File::open(path).map_err(|e| e.to_string())?;
        Ok(Reader(Some(Handle::new(BufReader::new(file)))))
    }))
}

pub fn rv_read_chunk(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if !(1..=MAX_BYTES).contains(&size) {
            return Err("read size must be between 1 byte and 16 MiB".into());
        }
        reader.with_reader(|input| {
            let mut buf = vec![0; size as usize];
            loop {
                match input.read(&mut buf) {
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    result => return Ok(Arc::from(&buf[..result?])),
                }
            }
        })
    }))
}

/// Unlike read_chunk, keep reading after a short read until EOF or size.
pub fn rv_read_up_to(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if size > MAX_BYTES {
            return Err("read size exceeds 16 MiB".into());
        }
        reader.with_reader(|input| {
            let mut bytes = Vec::new();
            input.take(size).read_to_end(&mut bytes)?;
            Ok(Arc::from(bytes))
        })
    }))
}

fn position(reader: Reader, target: SeekFrom) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || reader.with_file(|input| input.seek(target))))
}

pub fn rv_seek(reader: Reader, offset: u64) -> TaskFuture<Result<u64, String>> {
    position(reader, SeekFrom::Start(offset))
}

pub fn rv_seek_tail(reader: Reader, length: u64) -> TaskFuture<Result<u64, String>> {
    match i64::try_from(length) {
        Ok(n) => position(reader, SeekFrom::End(-n)),
        Err(_) => Box::pin(async { Err("tail length exceeds the signed seek range".into()) }),
    }
}

/// Return the distance traversed. A pipe may reach EOF early. A seekable
/// file can seek past EOF. Do not bypass bytes already in the read buffer.
pub fn rv_skip(reader: Reader, length: u64) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        fn consume(input: &mut dyn BufRead, length: u64) -> io::Result<u64> {
            io::copy(&mut input.take(length), &mut io::sink())
        }
        if reader.0.is_none() {
            return consume(&mut io::stdin().lock(), length).map_err(|e| e.to_string());
        }
        let distance = i64::try_from(length).map_err(|_| "skip exceeds the signed seek range")?;
        reader.with_file(|cursor| match cursor.seek(SeekFrom::Current(distance)) {
            Ok(_) => Ok(length),
            Err(e) if e.kind() == io::ErrorKind::NotSeekable => consume(cursor, length),
            Err(e) => Err(e),
        })
    }))
}

pub fn rv_read_all(reader: Reader, limit: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let bytes = reader.with_reader(|input| {
            let mut bytes = Vec::new();
            input
                .take(limit.saturating_add(1))
                .read_to_end(&mut bytes)?;
            Ok(bytes)
        })?;
        if bytes.len() as u64 > limit {
            return Err(format!("input exceeds {limit} bytes"));
        }
        Ok(Arc::from(bytes))
    }))
}

pub fn rv_next_line(reader: Reader) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        reader.with_reader(|input| {
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                return Ok(None);
            }
            if line.ends_with('\n') {
                line.pop();
                if line.ends_with('\r') {
                    line.pop();
                }
            }
            Ok(Some(line))
        })
    }))
}

pub fn rv_write_bytes(value: Arc<[u8]>) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let mut output = io::stdout().lock();
        output
            .write_all(&value)
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())
    }))
}

pub async fn rv_stdin_terminal() -> bool {
    use std::io::IsTerminal;
    io::stdin().is_terminal()
}

pub fn rv_close(reader: Reader) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        let file = reader.0.ok_or("cannot close standard input")?;
        file.take()?;
        Ok(())
    }))
}

pub async fn rv_with_reader<T>(
    file: PathBuf,
    body: impl AsyncFnOnce(Reader) -> Result<T, String>,
) -> Result<T, String> {
    let owner = rv_open(file).await?;
    let lifetime = Arc::new(());
    let reader = Reader(owner.0.as_ref().map(|state| state.scoped(&lifetime)));
    let result = body(reader).await;
    drop(lifetime);
    let close = rv_close(owner).await;
    let value = result?;
    close?;
    Ok(value)
}

pub fn rv_tell(reader: Reader) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        reader.with_file(|input| input.stream_position())
    }))
}

pub fn rv_read_exact(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if size > MAX_BYTES {
            return Err("read size exceeds 16 MiB".into());
        }
        reader.with_reader(|input| {
            let mut data = vec![0; size as usize];
            input.read_exact(&mut data)?;
            Ok(Arc::from(data))
        })
    }))
}

fn single(reader: Reader, consume: bool) -> TaskFuture<Result<Option<u64>, String>> {
    Box::pin(worker(move || {
        reader.with_reader(|input| {
            let value = input.fill_buf()?.first().copied();
            if consume && value.is_some() {
                input.consume(1);
            }
            Ok(value.map(u64::from))
        })
    }))
}

pub fn rv_peek_byte(reader: Reader) -> TaskFuture<Result<Option<u64>, String>> {
    single(reader, false)
}

pub fn rv_read_byte(reader: Reader) -> TaskFuture<Result<Option<u64>, String>> {
    single(reader, true)
}

// The byte limit excludes the terminator. A UTF-8 line can end in CRLF.
// A caller retaining a cursor may resume at the following record. The
// background producer stops at the first error, so it can fail immediately.
fn bounded_record(
    input: &mut dyn BufRead,
    delimiter: u8,
    limit: usize,
    line: bool,
    recover: bool,
) -> io::Result<Option<Vec<u8>>> {
    let mut data = Vec::new();
    let extra = if line { 2 } else { 1 };
    if input
        .take((limit + extra) as u64)
        .read_until(delimiter, &mut data)?
        == 0
    {
        return Ok(None);
    }
    let terminated = data.last() == Some(&delimiter);
    if terminated {
        data.pop();
        if line && data.last() == Some(&b'\r') {
            data.pop();
        }
    }
    if data.len() > limit {
        if recover && !terminated {
            input.skip_until(delimiter)?;
        }
        let kind = if line { "line" } else { "record" };
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("{kind} exceeds {limit} bytes"),
        ));
    }
    Ok(Some(data))
}

pub(crate) fn bounded_line(
    input: &mut dyn BufRead,
    limit: usize,
    recover: bool,
) -> io::Result<Option<String>> {
    bounded_record(input, b'\n', limit, true, recover)?
        .map(String::from_utf8)
        .transpose()
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
}

pub fn rv_next_line_bounded(
    reader: Reader,
    max_bytes: u64,
) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || {
        if !(1..=MAX_BYTES).contains(&max_bytes) {
            return Err("line limit must be between 1 byte and 16 MiB".into());
        }
        reader.with_reader(|input| bounded_line(input, max_bytes as usize, true))
    }))
}

pub fn rv_read_until(
    reader: Reader,
    delimiter: u64,
    max_bytes: u64,
) -> TaskFuture<Result<Option<Arc<[u8]>>, String>> {
    Box::pin(worker(move || {
        let byte = u8::try_from(delimiter).map_err(|_| "delimiter must fit in one byte")?;
        if !(1..=MAX_BYTES).contains(&max_bytes) {
            return Err("record limit must be between 1 byte and 16 MiB".into());
        }
        reader.with_reader(|input| {
            Ok(bounded_record(input, byte, max_bytes as usize, false, true)?.map(Arc::from))
        })
    }))
}
