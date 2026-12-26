// SPDX-License-Identifier: GPL-3.0-only
//! Bounded Read and Write adapters for the RustV Zstandard kernels. Keep
//! borrowed output files usable and return the sink only after the final
//! block has been written. The caller owns publication and durability.
use std::io::{self, Read, Write};

include!(concat!(env!("RUSTV_CORE_DIR"), "/zstandard.rs"));

#[path = "zstd/block_io.rs"]
mod blocks;

fn invalid(code: u64) -> io::Error {
    let reason = match code {
        1 => "invalid Zstandard magic",
        2 => "invalid Zstandard frame header",
        3 => "Zstandard frame requires a dictionary",
        4 => "Zstandard window exceeds size limit",
        5 => "invalid Zstandard block",
        6 => "Zstandard content length mismatch",
        7 => "Zstandard checksum mismatch",
        _ => "invalid Zstandard buffer size",
    };
    io::Error::new(io::ErrorKind::InvalidData, reason)
}

pub struct Encoder<W> {
    sink: W,
    level: u64,
    work: Vec<u8>,
    input: Vec<u8>,
    output: Vec<u8>,
}

impl<W: Write> Encoder<W> {
    pub fn new(mut sink: W, level: u64) -> io::Result<Self> {
        let block = rustv::rv_zstd_block_size() as usize;
        let mut work = vec![0; rustv::rv_zstd_encode_space() as usize];
        let mut output = vec![0; block + 6];
        let head = rustv::rv_zstd_header(&mut output) as usize;
        if head == 0 || !rustv::rv_zstd_encode_init(&mut work) {
            return Err(invalid(8));
        }
        blocks::write_buffer(&mut sink, &output[..head])?;
        Ok(Self {
            sink,
            level,
            work,
            input: Vec::with_capacity(block),
            output,
        })
    }

    fn block(&mut self, last: bool) -> io::Result<()> {
        let size = rustv::rv_zstd_encode_block(
            &self.input,
            &mut self.output,
            &mut self.work,
            self.level,
            last,
        ) as usize;
        if size == 0 {
            return Err(invalid(8));
        }
        blocks::write_buffer(&mut self.sink, &self.output[..size])?;
        self.input.clear();
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        self.block(true)?;
        Ok(self.sink)
    }
}

impl<W: Write> Write for Encoder<W> {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if data.is_empty() {
            return Ok(0);
        }
        let block = rustv::rv_zstd_block_size() as usize;
        if self.input.len() == block {
            self.block(false)?;
        }
        let n = data.len().min(block - self.input.len());
        self.input.extend_from_slice(&data[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        if !self.input.is_empty() {
            self.block(false)?;
        }
        blocks::flush(&mut self.sink)
    }
}

pub struct Decoder<R> {
    source: R,
    max_log: u64,
    next: rustv::rv_ZstdStep,
    cursor: usize,
    input: Vec<u8>,
    output: Vec<u8>,
    work: Vec<u8>,
    history: Vec<u8>,
}

impl<R: Read> Decoder<R> {
    pub fn new(source: R, max_log: u64) -> Self {
        let block = rustv::rv_zstd_block_size() as usize;
        let mut work = vec![0; rustv::rv_zstd_decode_space() as usize];
        Self {
            source,
            max_log,
            next: rustv::rv_zstd_begin(&mut work),
            cursor: 0,
            input: vec![0; block],
            output: vec![0; block],
            work,
            history: Vec::new(),
        }
    }

    fn advance(&mut self) -> io::Result<bool> {
        if self.next.p_error != 0 {
            return Err(invalid(self.next.p_error));
        }
        let skip = self.next.p_skip;
        if skip > 0 {
            let read = blocks::drain_input(&mut self.source, skip)?;
            if read != skip {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.next.p_skip = 0;
        }
        let input = &mut self.input[..self.next.p_need as usize];
        if !blocks::fill_input(&mut self.source, input, self.next.p_boundary)? {
            return Ok(false);
        }
        let need = self.next.p_history as usize;
        if need > self.history.len() {
            self.history
                .try_reserve_exact(need.next_power_of_two() - self.history.len())
                .map_err(io::Error::other)?;
            self.history.resize(need, 0);
        }
        self.next = rustv::rv_zstd_next(
            input,
            &mut self.work,
            &mut self.history,
            &mut self.output,
            self.max_log,
        );
        if self.next.p_error != 0 {
            return Err(invalid(self.next.p_error));
        }
        self.cursor = 0;
        Ok(true)
    }
}

impl<R: Read> Read for Decoder<R> {
    fn read(&mut self, dest: &mut [u8]) -> io::Result<usize> {
        if dest.is_empty() {
            return Ok(0);
        }
        while self.cursor == self.next.p_written as usize {
            if !self.advance()? {
                return Ok(0);
            }
        }
        let n = dest.len().min(self.next.p_written as usize - self.cursor);
        dest[..n].copy_from_slice(&self.output[self.cursor..self.cursor + n]);
        self.cursor += n;
        Ok(n)
    }
}

#[cfg(test)]
mod input_tests {
    use super::{Decoder, Encoder};
    use std::io::{self, Read, Write};

    struct Fragments<'a>(&'a [u8], bool);

    impl Read for Fragments<'_> {
        fn read(&mut self, part: &mut [u8]) -> io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let count = part.len().min(3);
            self.0.read(&mut part[..count])
        }
    }

    fn decode(bytes: &[u8]) -> io::Result<Vec<u8>> {
        let mut data = Vec::new();
        Decoder::new(Fragments(bytes, false), 27).read_to_end(&mut data)?;
        Ok(data)
    }

    #[test]
    fn interrupted_output_preserves_each_byte_and_honors_flush() {
        #[derive(Default)]
        struct Parts {
            sent: Vec<u8>,
            interrupted: bool,
            flushed: usize,
        }
        impl Write for Parts {
            fn write(&mut self, part: &[u8]) -> io::Result<usize> {
                self.interrupted = !self.interrupted;
                if self.interrupted {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let n = part.len().min(3);
                self.sent.extend_from_slice(&part[..n]);
                Ok(n)
            }
            fn flush(&mut self) -> io::Result<()> {
                self.flushed += 1;
                if self.flushed == 1 { return Err(io::ErrorKind::Interrupted.into()); }
                Ok(())
            }
        }
        let mut enc = Encoder::new(Parts::default(), 3).unwrap();
        enc.write_all(b"contents").unwrap();
        enc.flush().unwrap();
        enc.write_all(b" after flush").unwrap();
        let out = enc.finish().unwrap();
        assert_eq!(out.flushed, 2);
        assert_eq!(decode(&out.sent).unwrap(), b"contents after flush");
    }

    #[test]
    fn eof_is_optional_only_between_complete_frames() {
        let mut enc = Encoder::new(Vec::new(), 3).unwrap();
        enc.write_all(b"contents").unwrap();
        let frame = enc.finish().unwrap();
        let mut joined = frame.clone();
        assert_eq!(decode(b"").unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(decode(&frame).unwrap(), b"contents");
        joined.extend_from_slice(&0x184d2a50u32.to_le_bytes());
        joined.extend_from_slice(&8193u32.to_le_bytes());
        joined.extend_from_slice(&[0; 8193]);
        assert_eq!(decode(&joined[..joined.len()-1]).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        assert_eq!(decode(&joined).unwrap(), b"contents");
        joined.extend_from_slice(&frame);
        for n in 1..frame.len() {
            assert_eq!(decode(&joined[..joined.len()-n]).unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        }
        assert_eq!(decode(&joined).unwrap(), b"contentscontents");
    }
}
