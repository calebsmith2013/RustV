// SPDX-License-Identifier: GPL-3.0-only
//! Unix terminal handles and exact restoration of the original termios record.
use super::read::rustv;
use std::{
    ffi::c_int,
    io::{self, IsTerminal},
    mem::MaybeUninit,
    os::fd::{AsFd, AsRawFd, BorrowedFd},
};

#[cfg(target_vendor = "apple")]
type Flag = std::ffi::c_ulong;
#[cfg(not(target_vendor = "apple"))]
type Flag = u32;

#[cfg(any(
    target_env = "musl",
    target_os = "android",
    target_os = "aix",
    target_os = "nto",
    target_os = "solaris",
    target_os = "illumos",
    target_os = "cygwin",
    target_os = "emscripten"
))]
type Request = c_int;
#[cfg(not(any(
    target_env = "musl",
    target_os = "android",
    target_os = "aix",
    target_os = "nto",
    target_os = "solaris",
    target_os = "illumos",
    target_os = "cygwin",
    target_os = "emscripten"
)))]
type Request = std::ffi::c_ulong;

// tcgetattr and tcsetattr use libc's struct termios. Preserve the opaque
// speeds, control characters and padding. See tests/programs/runtime/tty_layout.c.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Modes {
    input: Flag,
    output: Flag,
    control: Flag,
    local: Flag,
    rest: [MaybeUninit<u8>; 256],
}

#[repr(C)]
#[derive(Default)]
struct Window {
    rows: u16,
    columns: u16,
    x_pixels: u16,
    y_pixels: u16,
}

extern "C" {
    #[cfg_attr(
        all(target_os = "linux", target_env = "gnu", target_arch = "sparc64"),
        link_name = "tcgetattr@GLIBC_2.2"
    )]
    fn tcgetattr(fd: c_int, modes: *mut Modes) -> c_int;
    #[cfg_attr(
        all(target_os = "linux", target_env = "gnu", target_arch = "sparc64"),
        link_name = "tcsetattr@GLIBC_2.2"
    )]
    fn tcsetattr(fd: c_int, action: c_int, modes: *const Modes) -> c_int;
    fn ioctl(fd: c_int, request: Request, ...) -> c_int;
}

fn settings() -> rustv::rv__Tty {
    rustv::rv__tty_settings(
        std::env::consts::OS.into(),
        std::env::consts::ARCH.into(),
        cfg!(target_env = "musl"),
    )
}

pub(crate) fn dimensions(handle: impl AsFd + IsTerminal) -> Option<(u64, u64)> {
    if !handle.is_terminal() {
        return None;
    }
    let mut size = Window::default();
    let fd = handle.as_fd().as_raw_fd();
    let request = settings().p_window as Request;
    // SAFETY: TIOCGWINSZ fills one winsize. The stream and storage outlive the call.
    if unsafe { ioctl(fd, request, &mut size as *mut Window) } < 0 {
        return None;
    }
    Some((size.columns.into(), size.rows.into()))
}

struct Restore<'a> {
    fd: BorrowedFd<'a>,
    tty: rustv::rv__Tty,
    saved: Option<Modes>,
}

impl Restore<'_> {
    fn apply(&self, modes: &Modes) -> io::Result<()> {
        // SAFETY: the modes are from tcgetattr on this descriptor and
        // remain available for the immediate, non-retaining update.
        if unsafe { tcsetattr(self.fd.as_raw_fd(), self.tty.p_now as c_int, modes) } < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }

    fn change(&mut self, quiet: bool) -> io::Result<()> {
        if quiet {
            let mut current = MaybeUninit::<Modes>::zeroed();
            // SAFETY: storage is aligned and larger than libc's termios.
            if unsafe { tcgetattr(self.fd.as_raw_fd(), current.as_mut_ptr()) } < 0 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: all four flag words are initialized. The opaque
            // remainder is never interpreted or read as initialized Rust bytes.
            let mut modes = unsafe { current.assume_init() };
            self.saved = Some(modes);
            modes.local = rustv::rv__tty_quiet(modes.local.into(), self.tty.p_echo) as Flag;
            self.apply(&modes)?;
        } else if let Some(saved) = &self.saved {
            self.apply(saved)?;
            self.saved = None;
        }
        Ok(())
    }
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        // Also restore after an unwind or retry a failed explicit restore.
        let _ = self.change(false);
    }
}

pub(super) fn secret(prompt: String) -> Result<Option<String>, String> {
    let stdin = io::stdin();
    // Serialize mode changes with readers sharing the process's stdin.
    let mut input = stdin.lock();
    let mut guard = Restore {
        fd: stdin.as_fd(),
        tty: settings(),
        saved: None,
    };
    rustv::rv__tty_prompt(
        stdin.is_terminal(),
        |quiet| guard.change(quiet).map_err(|e| e.to_string()),
        || super::prompted(&mut input, &prompt, true),
    )
}
