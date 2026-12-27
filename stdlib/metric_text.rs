// SPDX-License-Identifier: GPL-3.0-only
//! Kernel counter files have one owner. Discard bytes after the first
//! record only when the caller will not need the rest of the file.
use super::rustv;

mod prefix {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/read_prefix.rs"));
}

pub(crate) fn read(mut file: impl std::io::Read, limit: u64, first_line: bool) -> Option<String> {
    let mut data = Vec::new();
    let complete = rustv::rv__metric_text(limit, |cap| {
        if first_line {
            prefix::read_parts(&mut file, cap, &mut data, |part| {
                rustv::rv__metric_line(part.len() as u64, |i| part[i as usize].into())
                    .map(|n| n as usize)
            }).ok()
        } else {
            prefix::read_prefix(&mut file, cap, &mut data).ok()
        }
    });
    if !complete {
        return None;
    }
    String::from_utf8(data).ok()
}

#[cfg(test)]
mod tests {
    use super::read;
    use std::io;

    #[test]
    fn count_the_line_ending_and_ignore_the_following_bytes() {
        let raw = &b"a\r\n\xff"[..];
        assert_eq!(read(raw, 3, true).as_deref(), Some("a\r\n"));
        assert_eq!(read(raw, 2, true), None);
        assert_eq!(read(raw, 4, false), None);
        assert_eq!(read(&b"\n"[..], 0, true), None);
        assert_eq!(read(&b""[..], 0, false).as_deref(), Some(""));
        assert_eq!(read(&b"ab"[..], 2, false).as_deref(), Some("ab"));
        assert_eq!(read(&b"abc"[..], 2, false), None);
    }

    #[test]
    fn stop_on_the_first_lf_after_an_interrupted_multibyte_character() {
        let mut data = vec![b' '; 8191];
        data.extend_from_slice("雪\n".as_bytes());
        let mut rest = data.as_slice();
        struct Interrupted<'a>(&'a mut &'a [u8], usize);
        impl io::Read for Interrupted<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                self.1 += 1;
                match self.1 {
                    1 | 3 => self.0.read(buf),
                    2 => Err(io::ErrorKind::Interrupted.into()),
                    _ => panic!("requested another block after LF"),
                }
            }
        }
        let got = read(Interrupted(&mut rest, 0), data.len() as u64, true).unwrap();
        assert_eq!(got.as_bytes(), data);
    }
}
