// SPDX-License-Identifier: GPL-3.0-only
//! Borrow Unix descriptors across a readiness wait.
use std::{
    ffi::c_int,
    io,
    os::fd::{AsFd, BorrowedFd},
};

pub(super) use std::os::fd::AsFd as Descriptor;
pub(super) type Control = std::os::unix::net::UnixStream;

pub(super) fn control_pair() -> io::Result<(Control, Control)> {
    Control::pair()
}

const POLLIN: i16 = 1;
const POLLOUT: i16 = 4;

#[repr(C)]
struct Slot<'a> {
    fd: BorrowedFd<'a>,
    events: i16,
    received: i16,
}

fn input(file: &impl AsFd) -> Slot<'_> {
    Slot {
        fd: file.as_fd(),
        events: POLLIN,
        received: 0,
    }
}

// Linux poll uses an unsigned long count. Darwin and the BSDs use u32.
// Names and widths are checked in tests/programs/runtime/unix_process.c.
fn wait(slots: &mut [Slot<'_>], timeout: c_int) -> io::Result<bool> {
    #[cfg(any(
        target_os = "linux",
        target_os = "solaris",
        target_os = "illumos",
        target_os = "aix"
    ))]
    type Count = std::ffi::c_ulong;
    #[cfg(not(any(
        target_os = "linux",
        target_os = "solaris",
        target_os = "illumos",
        target_os = "aix"
    )))]
    type Count = u32;
    unsafe extern "C" {
        fn poll(fds: *mut Slot<'_>, count: Count, timeout: c_int) -> c_int;
    }
    let count = Count::try_from(slots.len()).map_err(|_| io::ErrorKind::InvalidInput)?;
    // SAFETY: every descriptor is borrowed for the call. The mutable
    // slice gives poll exactly count records to update.
    let result = unsafe { poll(slots.as_mut_ptr(), count, timeout) };
    if result < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(result > 0)
}

pub(super) type Source = std::sync::Arc<dyn AsFd + Send + Sync>;

// Wait for reads, writes, hangups or errors without holding the queue
// lock. Only drain the internal wake socket. The task owns all user I/O.
pub(super) fn ready(control: &Control, files: &[(Source, bool)]) -> io::Result<Vec<bool>> {
    use io::Read;
    let mut slots = Vec::with_capacity(files.len() + 1);
    slots.push(input(control));
    for (file, output) in files {
        slots.push(Slot {
            fd: file.as_fd(),
            events: if *output { POLLOUT } else { POLLIN },
            received: 0,
        });
    }
    wait(&mut slots, -1)?;
    if slots[0].received != 0 {
        let mut wake = control;
        let _ = wake.read(&mut [0; 1024]);
    }
    Ok(slots[1..].iter().map(|slot| slot.received != 0).collect())
}

// The isolated stdin relay may block without occupying a task worker.
pub(super) fn writable(file: &impl AsFd) -> io::Result<()> {
    let mut slot = input(file);
    slot.events = POLLOUT;
    wait(&mut [slot], -1).map(|_| ())
}

#[cfg(feature = "full")]
pub(super) fn wait_readable(file: &impl AsFd, millis: u64) -> io::Result<bool> {
    let timeout = c_int::try_from(millis).map_err(|_| io::ErrorKind::InvalidInput)?;
    // A hangup also wakes the reader so it can report EOF.
    wait(&mut [input(file)], timeout)
}

// Watch the stop socket even when the input descriptor stays busy.
// Report both observations so RustV can give cancellation priority.
#[cfg(any(target_os = "linux", target_os = "android"))]
pub(super) fn watch(stop: &impl AsFd, source: &impl AsFd) -> io::Result<(bool, bool)> {
    let mut slots = [input(stop), input(source)];
    wait(&mut slots, -1)?;
    Ok((slots[0].received != 0, slots[1].received & POLLIN != 0))
}

#[cfg(all(test, feature = "full"))]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
    };

    #[cfg(any(target_os = "linux", target_os = "android"))]
    #[test]
    fn cancellation_stays_visible_during_input() {
        let (stop, sender) = UnixStream::pair().unwrap();
        let (reader, mut writer) = UnixStream::pair().unwrap();
        writer.write_all(b"event").unwrap();
        assert_eq!(watch(&stop, &reader).unwrap(), (false, true));
        drop(sender);
        assert_eq!(watch(&stop, &reader).unwrap(), (true, true));
        drop(writer);
        assert_eq!(watch(&stop, &reader).unwrap(), (true, true));
    }

    #[test]
    fn readiness_does_not_consume_data_and_reports_hangup() {
        let (mut reader, mut writer) = UnixStream::pair().unwrap();
        assert!(!wait_readable(&reader, 0).unwrap());
        assert!(wait_readable(&reader, u64::MAX).is_err());
        writer.write_all(b"r").unwrap();
        assert!(wait_readable(&reader, 10).unwrap());
        assert!(wait_readable(&reader, 0).unwrap());
        let mut byte = [0];
        reader.read_exact(&mut byte).unwrap();
        assert_eq!(byte, *b"r");
        assert!(!wait_readable(&reader, 0).unwrap());
        drop(writer);
        assert!(wait_readable(&reader, 10).unwrap());
        assert_eq!(reader.read(&mut byte).unwrap(), 0);
    }
}
