// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! Gzip byte buffers on the SDK's blocking pool.

use flate2::{read::MultiGzDecoder, Compression, GzBuilder};
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    io::{Read, Write},
    sync::Arc,
};

fn encode(input: &[u8], level: u64) -> Result<Arc<[u8]>, String> {
    if level > 9 {
        return Err("gzip compression level must be in 0..=9".into());
    }
    let mut writer = GzBuilder::new()
        .mtime(0)
        .write(Vec::new(), Compression::new(level as u32));
    writer.write_all(input).map_err(|e| e.to_string())?;
    writer.finish().map(Arc::from).map_err(|e| e.to_string())
}

fn decode(input: &[u8], limit: u64) -> Result<Arc<[u8]>, String> {
    // Read one extra byte. An exact fit still checks the trailer, CRC and
    // any subsequent member, even for a zero-length output.
    let mut reader = MultiGzDecoder::new(input).take(limit.saturating_add(1));
    let mut output = Vec::new();
    reader.read_to_end(&mut output).map_err(|e| e.to_string())?;
    if output.len() as u64 > limit {
        return Err("gzip output exceeds the byte limit".into());
    }
    Ok(output.into())
}

pub fn compress(data: Arc<[u8]>, level: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || encode(&data, level)))
}

pub fn decompress(data: Arc<[u8]>, limit: u64) -> TaskFuture<Result<Arc<[u8]>, String>> {
    Box::pin(worker(move || decode(&data, limit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_header_and_binary_round_trip() {
        let input: Vec<_> = (0..=255u8).cycle().take(256 * 1024).collect();
        for level in [0, 1, 6, 9] {
            let data = encode(&input, level).unwrap();
            assert_eq!(data[..8], [31, 139, 8, 0, 0, 0, 0, 0]);
            assert_eq!(data, encode(&input, level).unwrap());
            assert_eq!(&*decode(&data, input.len() as u64).unwrap(), input);
            assert!(decode(&data, input.len() as u64 - 1).is_err());
        }
        assert!(encode(&[], 10).is_err());
        assert!(encode(&[], u64::MAX).is_err());
    }

    #[test]
    fn shared_limit_for_members() {
        let a = encode(b"one", 6).unwrap();
        let b = encode(b"two", 6).unwrap();
        let empty = encode(b"", 6).unwrap();
        assert!(decode(&empty, 0).unwrap().is_empty());
        assert!(decode(&a, 0).is_err());
        let members = [&*a, &*empty, &*b].concat();
        assert_eq!(&*decode(&members, 6).unwrap(), b"onetwo");
        assert!(decode(&members, 5).is_err());
    }

    #[test]
    fn check_trailer_even_at_exact_limit() {
        let mut data = encode(b"abc", 6).unwrap().to_vec();
        for len in 0..data.len() {
            assert!(decode(&data[..len], 3).is_err(), "accepted prefix {len}");
        }
        let crc = data.len() - 8;
        data[crc] ^= 1;
        assert!(decode(&data, 3).is_err());
        data[crc] ^= 1;
        data.push(1);
        assert!(decode(&data, 3).is_err());
    }
}
