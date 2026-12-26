// SPDX-License-Identifier: GPL-3.0-only
use super::rustv;
use rustv::rv__Send as SendStep;
use std::io::{self, Write};

// Some callers need the original OS error after RustV decides whether
// to retry a short or interrupted write. The callback owns no file lock.
pub(super) fn send_once(out: &mut dyn Write, bytes: &[u8], step: SendStep) -> io::Result<Option<u64>> {
    let result = match step {
        SendStep::v_Part(start, end) => out.write(&bytes[start as usize..end as usize]),
        SendStep::v_Flush => out.flush().map(|()| 0),
    };
    match result {
        Ok(n) => Ok(Some(n as u64)),
        Err(e) if e.kind() == io::ErrorKind::Interrupted => Ok(None),
        Err(e) => Err(e),
    }
}

pub(crate) fn write_buffer(out: &mut dyn Write, data: &[u8]) -> io::Result<()> {
    let mut cause = None;
    let mut kind = io::ErrorKind::InvalidData;
    let result = rustv::rv_write(data.len() as u64, |part| {
        match send_once(out, data, part) {
            Ok(count) => {
                if count == Some(0) {
                    kind = io::ErrorKind::WriteZero;
                }
                Ok(count)
            }
            Err(e) => {
                let message = e.to_string();
                cause = Some(e);
                Err(message)
            }
        }
    });
    result.map_err(|message| cause.unwrap_or_else(|| io::Error::new(kind, message)))
}
