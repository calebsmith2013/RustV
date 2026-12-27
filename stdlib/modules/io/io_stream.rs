// SPDX-License-Identifier: GPL-3.0-only
//! Shared cursors for byte streams. All OS I/O and locks stay on workers.
//! Stdin already has a process-wide buffer, so never wrap it in a second one.
use super::{handle::Handle, read::rustv};
use crate::error::Error;
use rustv_std::{prelude::TaskFuture, worker};
use std::fs::File;
use std::io::{self, BufRead, BufReader, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Arc;

const CLOSED: &str = "input already closed";

pub type Reader = super::pipelines::rv_Reader;

impl Reader {
    fn with_file<T>(
        &self,
        f: impl FnOnce(&mut BufReader<File>) -> io::Result<T>,
    ) -> Result<T, String> {
        let file = self
            .p_file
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
        if self.p_file.is_some() {
            self.with_file(|reader| f(reader))
        } else {
            f(&mut io::stdin().lock()).map_err(|e| e.to_string())
        }
    }
}

pub(super) fn open_input<T>(
    path: &std::path::Path,
    wrap: impl FnOnce(BufReader<File>) -> T,
) -> Result<Option<T>, Error> {
    match File::open(path) {
        Ok(file) => Ok(Some(wrap(BufReader::new(file)))),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(e) => Err(Error::native("open input", e)),
    }
}

fn buffered(path: &std::path::Path) -> Result<Option<Reader>, Error> {
    open_input(path, |input| Reader { p_file: Some(Handle::new(input)) })
}

pub fn rv_open(path: PathBuf) -> TaskFuture<Result<Reader, String>> {
    Box::pin(worker(move || rustv::rv_open(|| buffered(&path))))
}

pub fn rv_open_detailed(path: PathBuf) -> TaskFuture<Result<Reader, Error>> {
    Box::pin(worker(move || rustv::rv_open_detailed(|| buffered(&path))))
}

fn chunk(reader: &Reader, size: u64) -> Result<Arc<[u8]>, Error> {
    let read = |input: &mut dyn BufRead| {
        let mut buf = vec![0; size as usize];
        let count = rustv::rv__retry(|| match input.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
            Err(e) => Err(Error::native("read input", e)),
            Ok(n) => Ok(Some(n as u64)),
        })?;
        Ok(Arc::from(&buf[..count as usize]))
    };
    if let Some(handle) = &reader.p_file {
        let closed = |message| Error::failure("read input", "closed", message);
        let state = handle.state(CLOSED).map_err(closed)?;
        let mut guard = state.lock().map_err(|e| closed(e.to_string()))?;
        read(guard.as_mut().ok_or_else(|| closed(CLOSED.to_owned()))?)
    } else {
        read(&mut io::stdin().lock())
    }
}

pub fn rv_read_chunk(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_chunk(size, |n| chunk(&reader, n))
    }))
}

pub fn rv_read_chunk_detailed(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, Error>> {
    Box::pin(worker(move || {
        rustv::rv_read_chunk_detailed(size, |n| chunk(&reader, n))
    }))
}

mod prefix {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/read_prefix.rs"));
}
// SDK components such as Parquet link against this crate separately.
#[doc(hidden)]
pub use prefix::read_prefix;

mod blocks {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/io_input_blocks.rs"));
}
pub(crate) use blocks::{drain_input, fill_input};

#[cfg(test)]
#[path = "../tests/unit/input_blocks.rs"]
mod input_tests;

// Visit one prefix of the current buffer. Search in place and leave
// everything after the first delimiter available to the next operation.
fn visit(
    input: &mut dyn BufRead,
    limit: u64,
    delimiter: Option<u8>,
    output: Option<&mut Vec<u8>>,
) -> Result<Option<rustv::rv__InputChunk>, String> {
    use crate::native_core::rustv::rustv_modules::bytes::rv__locate;
    let part = match input.fill_buf() {
        Ok(part) => part,
        Err(e) if e.kind() == io::ErrorKind::Interrupted => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let size = (part.len() as u64).min(limit);
    let found = delimiter.and_then(|byte| {
        rv__locate(size, 0, byte.into(), true, |i| part[i as usize].into())
    });
    let count = found.map_or(size, |i| i + 1) as usize;
    if let Some(bytes) = output {
        bytes.extend_from_slice(&part[..count]);
    }
    input.consume(count);
    Ok(Some(rustv::rv__InputChunk(count as u64, found.is_some())))
}

pub(super) fn next_part(
    input: &mut dyn BufRead,
    limit: u64,
    output: Option<&mut Vec<u8>>,
) -> Result<Option<u64>, String> {
    Ok(visit(input, limit, None, output)?.map(|part| part.p_count))
}

pub(crate) fn through(
    input: &mut dyn BufRead,
    limit: u64,
    delimiter: u8,
    mut output: Option<&mut Vec<u8>>,
) -> Result<u64, String> {
    rustv::rv__collect_parts(limit, 65536, |size| {
        visit(input, size, Some(delimiter), output.as_deref_mut())
    })
}

pub(crate) fn line_bytes(input: &mut dyn BufRead, budget: u64) -> io::Result<String> {
    let mut data = Vec::new();
    through(input, budget, b'\n', Some(&mut data)).map_err(io::Error::other)?;
    String::from_utf8(data).map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "stream did not contain valid UTF-8"))
}

fn pull(
    input: &mut dyn BufRead,
    limit: u64,
    exact: bool,
    mut output: Option<&mut Vec<u8>>,
) -> Result<u64, String> {
    rustv::rv__collect_input(limit, 65536, exact, |size| {
        next_part(input, size, output.as_deref_mut())
    })
}

fn block(reader: &Reader, size: u64, exact: bool) -> Result<Arc<[u8]>, String> {
    reader.with_reader(|input| {
        let mut data = Vec::new();
        pull(input, size, exact, Some(&mut data)).map_err(io::Error::other)?;
        Ok(data.into())
    })
}

pub fn rv_read_up_to(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_up_to(size, |n, exact| block(&reader, n, exact))
    }))
}

pub fn rv_read_exact(reader: Reader, size: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_exact(size, |n, exact| block(&reader, n, exact))
    }))
}

pub fn rv_seek(reader: Reader, offset: u64) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        rustv::rv_seek(reader.p_file.is_none(), offset, |position| {
            reader.with_file(|input| input.seek(SeekFrom::Start(position)))
        })
    }))
}

pub fn rv_seek_tail(reader: Reader, length: u64) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        rustv::rv_seek_tail(length, |offset| {
            reader.with_file(|cursor| cursor.seek(SeekFrom::End(offset)))
        })
    }))
}

pub fn rv_skip(reader: Reader, length: u64) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        let distance = rustv::rv__distance(reader.p_file.is_none(), length)?;
        let consume = |input: &mut dyn BufRead, count: u64| {
            pull(input, count, false, None).map(Some)
        };
        let Some(handle) = &reader.p_file else {
            return rustv::rv_skip(distance, length, |_, n| consume(&mut io::stdin().lock(), n));
        };
        let state = handle.state(CLOSED)?;
        let mut guard = state.lock().map_err(|e| e.to_string())?;
        let file = guard.as_mut().ok_or(CLOSED)?;
        rustv::rv_skip(distance, length, |offset, count| {
            let Some(offset) = offset else {
                return consume(file, count);
            };
            match file.seek(SeekFrom::Current(offset)) {
                Ok(_) => Ok(Some(count)),
                Err(e) if e.kind() == io::ErrorKind::NotSeekable => Ok(None),
                Err(e) => Err(e.to_string()),
            }
        })
    }))
}

pub fn rv_read_all(reader: Reader, limit: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || {
        let mut bytes = Vec::new();
        rustv::rv_read_all(limit, |budget| {
            reader.with_reader(|input| {
                pull(input, budget, false, Some(&mut bytes)).map_err(io::Error::other)
            })
        })?;
        Ok(bytes.into())
    }))
}

fn suffix(data: &[u8]) -> rustv::rv__Suffix {
    let mut iter = data.iter().rev().copied();
    rustv::rv__Suffix {
        p_count: data.len() as u64,
        p_last: iter.next().unwrap_or_default().into(),
        p_prior: iter.next().unwrap_or_default().into(),
    }
}

pub(super) fn read_line(input: &mut dyn BufRead) -> io::Result<Option<String>> {
    let mut line = line_bytes(input, u64::MAX)?;
    Ok(rustv::rv_next_line(suffix(line.as_bytes())).map(|count| {
        line.truncate(count as usize);
        line
    }))
}

pub fn rv_next_line(reader: Reader) -> TaskFuture<Result<Option<String>, String>> {
    Box::pin(worker(move || reader.with_reader(read_line)))
}

pub fn rv_close(reader: Reader) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        rustv::rv_close(reader.p_file.is_none(), || {
            reader.p_file.as_ref().expect("file input").take()?;
            Ok(())
        })
    }))
}

pub async fn rv_with_reader<T>(
    file: PathBuf,
    body: impl AsyncFnOnce(Reader) -> Result<T, String>,
) -> Result<T, String> {
    let mut call = super::handle::Loan {
        run: Some(body),
        result: None,
        lend: |owner: Reader, lifetime| Reader {
            p_file: owner.p_file.as_ref().map(|state| state.scoped(lifetime)),
        },
    };
    super::pipelines::rv_with_reader(file, &mut call).await?;
    Ok(call.result.expect("successful reader callback"))
}

pub fn rv_tell(reader: Reader) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        rustv::rv_tell(reader.p_file.is_none(), || {
            reader.with_file(|input| input.stream_position())
        })
    }))
}

fn single(reader: Reader, consume: bool) -> TaskFuture<Result<Option<u64>, String>> {
    Box::pin(worker(move || {
        reader.with_reader(|input| {
            let first = input.fill_buf()?.first().map_or(256, |&byte| byte as u64);
            Ok(if consume {
                rustv::rv_read_byte(first, || input.consume(1))
            } else {
                rustv::rv_peek_byte(first)
            })
        })
    }))
}

pub fn rv_peek_byte(reader: Reader) -> TaskFuture<Result<Option<u64>, String>> {
    single(reader, false)
}

pub fn rv_read_byte(reader: Reader) -> TaskFuture<Result<Option<u64>, String>> {
    single(reader, true)
}

fn bounded_record(
    input: &mut dyn BufRead,
    delimiter: u8,
    limit: usize,
    line: bool,
    recover: bool,
) -> io::Result<Option<Vec<u8>>> {
    let mut data = Vec::new();
    let length = rustv::rv__record(delimiter.into(), limit as u64, line, recover, |budget| {
        match budget {
            Some(n) => through(input, n, delimiter, Some(&mut data)),
            None => through(input, u64::MAX, delimiter, None),
        }?;
        Ok(suffix(&data))
    })
    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    Ok(length.map(|count| {
        data.truncate(count as usize);
        data
    }))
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
        rustv::rv_next_line_bounded(max_bytes, |limit| {
            reader.with_reader(|input| bounded_line(input, limit as usize, true))
        })
    }))
}

pub fn rv_read_until(
    reader: Reader,
    delimiter: u64,
    max_bytes: u64,
) -> TaskFuture<Result<Option<Arc<[u8]>>, String>> {
    Box::pin(worker(move || {
        rustv::rv_read_until(delimiter, max_bytes, |byte, limit| {
            reader.with_reader(|input| {
                Ok(bounded_record(input, byte, limit as usize, false, true)?.map(Arc::from))
            })
        })
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::Read;

    #[test]
    fn raw_prefix_preserves_position_short_reads_and_native_errors() {
        let data = vec![0x7b; 65538];
        for size in [0, 1, 8191, 8192, 8193, 65535, 65536, 65537, u64::MAX] {
            let mut bytes = vec![0x61];
            let mut source = io::Cursor::new(&data);
            let count = read_prefix(&mut source, size, &mut bytes).unwrap();
            assert_eq!(count, size.min(data.len() as u64));
            assert_eq!(source.position(), count);
            assert_eq!(bytes[0], 0x61);
            assert_eq!(&bytes[1..], &data[..count as usize]);
        }
        struct Child(u8);
        impl Read for Child {
            fn read(&mut self, dst: &mut [u8]) -> io::Result<usize> {
                assert!(!dst.is_empty());
                self.0 += 1;
                match self.0 {
                    1 | 3 => Err(io::ErrorKind::Interrupted.into()),
                    2 | 4 => { dst[0] = self.0; Ok(1) }
                    _ => Err(io::Error::from_raw_os_error(123)),
                }
            }
        }
        let mut output = Vec::new();
        let mut reader = Child(0);
        assert_eq!(read_prefix(&mut reader, 2, &mut output).unwrap(), 2);
        assert_eq!(output, [2, 4]);
        assert_eq!(reader.0, 4);
        let error = read_prefix(reader, 1, &mut output).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(123));
        assert_eq!(output, [2, 4]);
    }

    #[test]
    fn delimiter_scans_respect_prefix_and_preserve_the_following_bytes() {
        for length in [0, 1, 7, 8, 31, 32, 33, 63, 64, 65, 8191, 65535, 65536, 65537] {
            let mut bytes = vec![0xff; length];
            bytes.extend_from_slice(b"\0next\0after");
            let mut input = io::Cursor::new(bytes);
            let mut data = Vec::new();
            assert_eq!(through(&mut input, length as u64, 0, None), Ok(length as u64));
            assert_eq!(input.fill_buf().unwrap(), b"\0next\0after");
            input.set_position(0);
            assert_eq!(through(&mut input, u64::MAX, 0, Some(&mut data)), Ok(length as u64 + 1));
            assert_eq!(data, &input.get_ref()[..=length]);
            assert_eq!(through(&mut input, u64::MAX, 0, None), Ok(5));
            assert_eq!(input.fill_buf().unwrap(), b"after");
        }
    }

    #[test]
    fn lines_cross_buffers_and_recover_after_bad_text() {
        for width in 1..=9 {
            let data = b"\xe9\x9b\xaa\r\nbad\xff\nnext\nfinal\r";
            let mut input = BufReader::with_capacity(width, &data[..]);
            assert_eq!(read_line(&mut input).unwrap().unwrap(), "雪");
            let expected = (&data[5..]).read_line(&mut String::new()).unwrap_err();
            assert_eq!(read_line(&mut input).unwrap_err().to_string(), expected.to_string());
            assert_eq!(read_line(&mut input).unwrap().unwrap(), "next");
            assert_eq!(read_line(&mut input).unwrap().unwrap(), "final\r");
            assert_eq!(read_line(&mut input).unwrap(), None);
        }
    }

    struct Interrupted {
        next: u8,
        retry: bool,
    }

    impl Read for Interrupted {
        fn read(&mut self, data: &mut [u8]) -> io::Result<usize> {
            self.retry = !self.retry;
            if self.retry {
                return Err(io::ErrorKind::Interrupted.into());
            }
            if self.next == 9 {
                return Err(io::Error::other("lost stream"));
            }
            let n = data.len().min(3);
            for byte in &mut data[..n] {
                *byte = self.next;
                self.next += 1;
            }
            Ok(n)
        }
    }

    #[test]
    fn interrupted_prefix_and_skip_share_the_cursor() {
        let mut input = BufReader::new(Interrupted { next: 0, retry: false });
        let mut data = Vec::new();
        assert_eq!(pull(&mut input, 4, true, Some(&mut data)), Ok(4));
        assert_eq!(pull(&mut input, 3, false, None), Ok(3));
        assert_eq!(pull(&mut input, 2, true, Some(&mut data)), Ok(2));
        assert_eq!(data, [0, 1, 2, 3, 7, 8]);
        assert_eq!(pull(&mut input, 0, true, None), Ok(0));
        assert_eq!(pull(&mut input, u64::MAX, false, None).unwrap_err(), "lost stream");
    }

    #[test]
    fn large_buffer_and_partial_exact_read_match_standard_input_errors() {
        let data: Vec<u8> = (0..=u16::MAX).map(|i| i as u8).chain([42, 7]).collect();
        let mut input = io::Cursor::new(&data);
        let mut result = Vec::new();
        assert_eq!(pull(&mut input, 65536, true, Some(&mut result)), Ok(65536));
        assert_eq!(result, data[..65536]);
        assert_eq!(input.fill_buf().unwrap(), [42, 7]);
        let expected = (&data[65536..]).read_exact(&mut [0; 3]).unwrap_err();
        assert_eq!(pull(&mut input, 3, true, None).unwrap_err(), expected.to_string());
        assert_eq!(input.position(), data.len() as u64);
        assert_eq!(pull(&mut input, u64::MAX, false, None), Ok(0));
    }
}
