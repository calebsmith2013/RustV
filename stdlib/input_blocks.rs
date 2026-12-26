// SPDX-License-Identifier: GPL-3.0-only
//! Borrow the caller's buffer directly. RustV plans each slice, including
//! the retry after an interruption. Keep the OS error for native callers.
use super::rustv;
use std::io::{self, Read};

fn attempt(
    input: &mut impl Read,
    part: &mut [u8],
    cause: &mut Option<io::Error>,
) -> Result<Option<u64>, String> {
    match input.read(part) {
        Ok(n) => Ok(Some(n as u64)),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(e) => {
            *cause = Some(e);
            Err(String::new())
        }
    }
}

pub(crate) fn fill_input(
    input: &mut impl Read,
    data: &mut [u8],
    optional: bool,
) -> io::Result<bool> {
    let mut cause = None;
    let mut eof = false;
    rustv::rv__fill_input(data.len() as u64, optional, |offset, count| {
        let part = &mut data[offset as usize..][..count as usize];
        let n = attempt(input, part, &mut cause)?;
        eof = n == Some(0);
        Ok(n)
    })
    .map_err(|message| {
        cause.unwrap_or_else(|| {
            let kind = if eof { io::ErrorKind::UnexpectedEof } else { io::ErrorKind::InvalidData };
            io::Error::new(kind, message)
        })
    })
}

pub(crate) fn drain_input(input: &mut impl Read, limit: u64) -> io::Result<u64> {
    let mut buffer = [0; 8192];
    let mut cause = None;
    rustv::rv__collect_input(limit, buffer.len() as u64, false, |size| {
        attempt(input, &mut buffer[..size as usize], &mut cause)
    })
    .map_err(|message| cause.unwrap_or_else(|| io::Error::new(io::ErrorKind::InvalidData, message)))
}
