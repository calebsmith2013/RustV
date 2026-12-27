// SPDX-License-Identifier: GPL-3.0-only
//! BSD kqueue calls. A vnode registration keeps no userspace pointers.
use std::{
    ffi::{c_int, c_long},
    io,
    os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd},
    ptr,
};

#[cfg(target_os = "netbsd")]
type Count = usize;
#[cfg(not(target_os = "netbsd"))]
type Count = c_int;

#[cfg(all(target_os = "freebsd", target_arch = "x86"))]
type Seconds = i32;
#[cfg(not(all(target_os = "freebsd", target_arch = "x86")))]
type Seconds = i64;

#[repr(C)]
struct Timeout {
    seconds: Seconds,
    nanos: c_long,
}

// Only the common prefix is needed. Submit or read one record at a time
// so a FreeBSD extension or an older data field never changes our stride.
// kqueue_layout.c checks all prefix offsets and the backing space.
#[repr(C, align(16))]
#[derive(Default)]
struct Event {
    ident: usize,
    #[cfg(target_os = "netbsd")]
    filter: u32,
    #[cfg(not(target_os = "netbsd"))]
    filter: u16,
    #[cfg(target_os = "netbsd")]
    flags: u32,
    #[cfg(not(target_os = "netbsd"))]
    flags: u16,
    notes: u32,
    // Include any padding before data. Clear data, udata and ext on input.
    tail: [[u8; 32]; 2],
}

extern "C" {
    fn kqueue() -> c_int;
    fn fcntl(fd: c_int, op: c_int, ...) -> c_int;
    #[cfg_attr(target_os = "netbsd", link_name = "__kevent50")]
    fn kevent(
        fd: c_int,
        changes: *const Event,
        change_count: Count,
        events: *mut Event,
        event_count: Count,
        timeout: *const Timeout,
    ) -> c_int;
}

pub(super) struct Queue(OwnedFd);

impl Queue {
    pub(super) fn open() -> io::Result<Self> {
        // SAFETY: kqueue takes no pointers. A successful call transfers one descriptor.
        let fd = unsafe { kqueue() };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the descriptor is new and has no other owner.
        let queue = Self(unsafe { OwnedFd::from_raw_fd(fd) });
        const F_SETFD: c_int = 2;
        const FD_CLOEXEC: c_int = 1;
        // SAFETY: F_SETFD takes an integer. The queue owns fd through this call.
        if unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(queue)
    }

    pub(super) fn add(
        &self,
        file: BorrowedFd<'_>,
        filter: u64,
        changes: u64,
        notes: u64,
    ) -> io::Result<()> {
        let record = Event {
            ident: file.as_raw_fd() as usize,
            filter: filter as _,
            flags: changes as _,
            notes: notes as _,
            ..Event::default()
        };
        // SAFETY: one fully initialized input record, no output or timeout.
        // The kernel copies the record. The monitor owns each watched file.
        if unsafe {
            kevent(
                self.0.as_raw_fd(),
                &record,
                1,
                ptr::null_mut(),
                0,
                ptr::null(),
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    pub(super) fn read(&self, millis: u64) -> io::Result<Option<(usize, u64, u64)>> {
        let timeout = Timeout {
            seconds: (millis / 1000) as _,
            nanos: ((millis % 1000) * 1_000_000) as _,
        };
        let mut record = Event::default();
        // SAFETY: the descriptor, timeout and one aligned output buffer
        // are live for the call. No input records or pointers are retained.
        match unsafe { kevent(self.0.as_raw_fd(), ptr::null(), 0, &mut record, 1, &timeout) } {
            -1 => Err(io::Error::last_os_error()),
            0 => Ok(None),
            _ => Ok(Some((
                record.ident,
                record.filter.into(),
                record.flags.into(),
            ))),
        }
    }
}
