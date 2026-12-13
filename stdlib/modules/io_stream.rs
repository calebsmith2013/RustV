// SPDX-License-Identifier: GPL-3.0-only
//! Shared cursors for byte streams. All OS I/O and locks stay on workers.
//! Stdin already has a process-wide buffer, so never wrap it in a second one.
use rustv_std::{prelude::TaskFuture, worker};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct Reader(Option<Arc<Mutex<BufReader<File>>>>);

impl Reader {
    pub(crate) fn with_reader<T>(
        &self,
        f: impl FnOnce(&mut dyn BufRead) -> io::Result<T>,
    ) -> Result<T, String> {
        match &self.0 {
            Some(file) => {
                let mut reader = file.lock().map_err(|e| e.to_string())?;
                f(&mut *reader)
            }
            None => f(&mut io::stdin().lock()),
        }
        .map_err(|e| e.to_string())
    }
}

pub async fn rv_stdin() -> Reader {
    Reader(None)
}

pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
    Box::pin(worker(move || {
        let file = File::open(path).map_err(|e| e.to_string())?;
        Ok(Reader(Some(Arc::new(Mutex::new(BufReader::new(file))))))
    }))
}

pub fn rv_read_chunk(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        if !(1..=16 * 1024 * 1024).contains(&size) {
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
        if size > 16 * 1024 * 1024 {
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
    Box::pin(worker(move || {
        let file = reader
            .0
            .ok_or("standard input does not support absolute positioning")?;
        let mut cursor = file.lock().map_err(|e| e.to_string())?;
        cursor.seek(target).map_err(|e| e.to_string())
    }))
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
        if let Some(file) = reader.0 {
            let mut cursor = file.lock().map_err(|e| e.to_string())?;
            let distance =
                i64::try_from(length).map_err(|_| "skip exceeds the signed seek range")?;
            match cursor.seek(SeekFrom::Current(distance)) {
                Ok(_) => Ok(length),
                Err(e) if e.kind() == io::ErrorKind::NotSeekable => consume(&mut *cursor, length),
                Err(e) => Err(e),
            }
        } else {
            consume(&mut io::stdin().lock(), length)
        }
        .map_err(|e| e.to_string())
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
