// SPDX-License-Identifier: GPL-3.0-only
//! Exclusive, named staging files. RustV verifies the source and chooses
//! which filesystem operation may publish it.
use super::{id, Entry};
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

pub struct NamedFile(Entry);

impl NamedFile {
    pub fn new_in(parent: impl AsRef<Path>) -> io::Result<Self> {
        Self::with_mode(parent.as_ref(), 0o600)
    }

    pub fn with_mode(parent: &Path, mode: u64) -> io::Result<Self> {
        if !id::rv__temporary_mode(mode) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid file mode",
            ));
        }
        let mut options = File::options();
        options.create_new(true).read(true).write(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(mode as u32);
        }
        Self::with_opener(parent, |path| options.open(path))
    }

    /// For callers that install a private security descriptor at creation.
    /// The supplied operation must exclusively create a new file.
    pub fn with_opener(
        parent: &Path,
        mut create_new: impl FnMut(&Path) -> io::Result<File>,
    ) -> io::Result<Self> {
        Entry::create(parent, ".tmp", "", false, |name| create_new(name).map(Some)).map(Self)
    }

    pub(super) fn into_entry(self) -> Entry {
        self.0
    }

    pub fn path(&self) -> &Path {
        self.0.path()
    }

    pub fn as_file(&self) -> &File {
        &self.0.entry().p_original.p_handle
    }

    pub fn persist(self, destination: impl AsRef<Path>) -> io::Result<()> {
        self.install(destination.as_ref(), true)
    }

    pub fn persist_noclobber(self, destination: impl AsRef<Path>) -> io::Result<()> {
        self.install(destination.as_ref(), false)
    }

    fn install(self, destination: &Path, replace: bool) -> io::Result<()> {
        let mut cause = None;
        let moved = id::rv_publish(
            self.0.entry().clone(),
            destination.to_owned(),
            replace,
            |method, from, to| {
                use id::rv_Install::*;
                let result = match method {
                    v_Replace => fs::rename(from, to),
                    v_Exclusive => publish_new(&from, &to),
                    v_Link => fs::hard_link(from, to),
                };
                match result {
                    Ok(()) => Ok(true),
                    Err(e) if matches!(method, v_Exclusive) && unsupported(&e) => Ok(false),
                    Err(e) => {
                        let message = e.to_string();
                        cause = Some(e);
                        Err(message)
                    }
                }
            },
        )
        .map_err(|message| cause.unwrap_or_else(|| io::Error::other(message)))?;
        if moved {
            self.0.keep();
        }
        Ok(())
    }
}

impl Write for NamedFile {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        self.as_file().write(data)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.as_file().flush()
    }
}

fn unsupported(error: &io::Error) -> bool {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::io::Errno;
        if matches!(
            Errno::from_io_error(error),
            Some(Errno::NOSYS | Errno::INVAL | Errno::OPNOTSUPP)
        ) {
            return true;
        }
    }
    error.kind() == io::ErrorKind::Unsupported
}

/// Never replace an entry another publisher has just created.
pub fn publish_new(source: &Path, destination: &Path) -> io::Result<()> {
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        renameat_with(CWD, source, CWD, destination, RenameFlags::NOREPLACE)?;
        Ok(())
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        const MOVEFILE_WRITE_THROUGH: u32 = 8;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileExW(source: *const u16, destination: *const u16, flags: u32) -> i32;
        }
        fn wide(path: &Path) -> io::Result<Vec<u16>> {
            let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
            if !id::rv__temporary_windows_name(name.len() as u64, |i| name[i as usize].into()) {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "NUL in path"));
            }
            name.push(0);
            Ok(name)
        }
        let from = wide(source)?;
        let to = wide(destination)?;
        // Both buffers are NUL-terminated and live through the call. Omit
        // REPLACE_EXISTING so a concurrent publisher keeps its entry.
        if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), MOVEFILE_WRITE_THROUGH) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "atomic publication unavailable",
    ))
}
