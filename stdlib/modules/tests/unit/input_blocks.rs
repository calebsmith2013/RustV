// SPDX-License-Identifier: GPL-3.0-only
use super::{drain_input, fill_input};
use std::io::{self, Read};

struct Pieces<'a>(&'a [u8], bool);

impl Read for Pieces<'_> {
    fn read(&mut self, part: &mut [u8]) -> io::Result<usize> {
        assert!(!part.is_empty());
        self.1 = !self.1;
        if self.1 {
            return Err(io::ErrorKind::Interrupted.into());
        }
        let n = part.len().min(self.0.len()).min(3);
        part[..n].copy_from_slice(&self.0[..n]);
        self.0 = &self.0[n..];
        Ok(n)
    }
}

#[test]
fn interrupted_frames_leave_the_next_record_unread() {
    let mut source = Pieces(b"header12345678end", false);
    let mut output = [0; 6];
    assert!(fill_input(&mut source, &mut [], true).unwrap());
    assert!(fill_input(&mut source, &mut output, true).unwrap());
    assert_eq!(&output, b"header");
    assert_eq!(drain_input(&mut source, 8).unwrap(), 8);
    assert_eq!(source.0, b"end");
    let e = fill_input(&mut source, &mut output, true).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::UnexpectedEof);
    assert_eq!(&output[..3], b"end");
    assert!(!fill_input(&mut source, &mut output, true).unwrap());
    let e = fill_input(&mut source, &mut output, false).unwrap_err();
    assert_eq!(e.kind(), io::ErrorKind::UnexpectedEof);
    assert_eq!(drain_input(&mut source, u64::MAX).unwrap(), 0);
    let data = vec![1; 16385];
    let mut slice = data.as_slice();
    assert_eq!(drain_input(&mut slice, u64::MAX).unwrap(), 16385);
}

#[test]
fn block_errors_keep_the_os_code_and_reject_bad_counts() {
    struct Broken(bool);
    impl Read for Broken {
        fn read(&mut self, part: &mut [u8]) -> io::Result<usize> {
            if self.0 { Ok(part.len()+1) } else { Err(io::Error::from_raw_os_error(5)) }
        }
    }
    let mut data = [0; 4];
    assert_eq!(fill_input(&mut Broken(false), &mut data, true).unwrap_err().raw_os_error(), Some(5));
    assert_eq!(drain_input(&mut Broken(false), 4).unwrap_err().raw_os_error(), Some(5));
    assert_eq!(fill_input(&mut Broken(true), &mut data, false).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(drain_input(&mut Broken(true), 4).unwrap_err().kind(), io::ErrorKind::InvalidData);
}
