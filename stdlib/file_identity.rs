// SPDX-License-Identifier: GPL-3.0-only
//! Keep an open handle for each temporary entry. RustV checks its kind
//! and compares identities before publication, traversal or cleanup.
mod host {
    use super::rustv::rv_Info;
    use std::{fs::File, io, path::PathBuf, sync::Arc};

    pub(crate) type Handle = Arc<File>;

    pub(super) fn rv_child(parent: PathBuf, leaf: String) -> PathBuf {
        parent.join(leaf)
    }

    pub(super) fn rv_remove_entry(name: PathBuf, directory: bool) -> Result<(), String> {
        let result = if directory {
            std::fs::remove_dir_all(name)
        } else {
            std::fs::remove_file(name)
        };
        result.map_err(|error| error.to_string())
    }

    #[cfg(unix)]
    pub(super) fn rv_open_entry(name: PathBuf) -> Result<Handle, String> {
        use rustix::fs::{open, Mode, OFlags};
        // Never follow a final link or block on a substituted FIFO.
        #[cfg(target_os = "linux")]
        let access = OFlags::PATH;
        #[cfg(not(target_os = "linux"))]
        let access = OFlags::RDONLY | OFlags::NONBLOCK;
        open(
            name,
            access | OFlags::NOFOLLOW | OFlags::CLOEXEC,
            Mode::empty(),
        )
        .map(|fd| Arc::new(File::from(fd)))
        .map_err(|e| io::Error::from(e).to_string())
    }

    #[cfg(unix)]
    pub(super) fn rv_information(handle: Handle) -> Result<rv_Info, String> {
        handle.metadata().map(info).map_err(|e| e.to_string())
    }

    // A writer can restore mode 000 before committing. Inspect the
    // name without requiring read access or following a final symlink.
    #[cfg(unix)]
    pub(super) fn rv_observe(name: PathBuf) -> Result<rv_Info, String> {
        std::fs::symlink_metadata(name)
            .map(info)
            .map_err(|e| e.to_string())
    }

    #[cfg(not(unix))]
    pub(super) fn rv_observe(name: PathBuf) -> Result<rv_Info, String> {
        rv_information(rv_open_entry(name)?)
    }

    #[cfg(unix)]
    fn info(info: std::fs::Metadata) -> rv_Info {
        use std::os::unix::fs::MetadataExt;
        rv_Info(
            info.is_dir(),
            info.is_file(),
            info.is_symlink(),
            info.dev(),
            info.ino(),
            0,
            false,
        )
    }

    #[cfg(windows)]
    pub(super) fn rv_open_entry(name: PathBuf) -> Result<Handle, String> {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        File::options()
            .access_mode(0)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(name)
            .map(Arc::new)
            .map_err(|e| e.to_string())
    }

    #[cfg(windows)]
    pub(super) fn rv_information(handle: Handle) -> Result<rv_Info, String> {
        use std::{
            ffi::c_void,
            os::windows::{fs::MetadataExt, io::AsRawHandle},
        };

        // tests/programs/packages/temporary_layout.c verifies both layouts.
        const FILE_ID_INFO: i32 = 18;

        #[repr(C, align(8))]
        #[derive(Default)]
        struct FileId {
            volume: u64,
            low: u64,
            high: u64,
        }

        #[repr(C)]
        #[derive(Default)]
        struct LegacyId {
            attributes_and_times: [u32; 7],
            volume: u32,
            length_and_links: [u32; 3],
            high: u32,
            low: u32,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetFileInformationByHandleEx(
                handle: *mut c_void,
                class: i32,
                data: *mut c_void,
                size: u32,
            ) -> i32;
            fn GetFileInformationByHandle(handle: *mut c_void, data: *mut LegacyId) -> i32;
        }

        let info = handle.metadata().map_err(|e| e.to_string())?;
        let make = |volume, low, high, wide| {
            super::rustv::rv__identity_windows(
                info.is_dir(),
                info.is_file(),
                info.file_attributes().into(),
                volume,
                low,
                high,
                wide,
            )
        };
        let raw = handle.as_raw_handle();
        let mut id = FileId::default();
        // SAFETY: the handle stays open. The selector, size and writable
        // buffer describe FILE_ID_INFO, including both halves of a ReFS ID.
        if unsafe {
            GetFileInformationByHandleEx(
                raw,
                FILE_ID_INFO,
                (&raw mut id).cast(),
                size_of::<FileId>() as u32,
            )
        } != 0
        {
            return Ok(make(id.volume, id.low, id.high, true));
        }
        let error = io::Error::last_os_error();
        let code = error.raw_os_error().unwrap_or_default() as u32;
        if !super::rustv::rv__identity_windows_fallback(code.into()) {
            return Err(error.to_string());
        }
        let mut id = LegacyId::default();
        // SAFETY: the same live handle and a writable BY_HANDLE_FILE_INFORMATION.
        if unsafe { GetFileInformationByHandle(raw, &mut id) } == 0 {
            return Err(io::Error::last_os_error().to_string());
        }
        Ok(make(id.volume.into(), id.low.into(), id.high.into(), false))
    }

    #[cfg(not(any(windows, unix)))]
    pub(super) fn rv_open_entry(_: PathBuf) -> Result<Handle, String> {
        Err("file identity unavailable".to_owned())
    }

    #[cfg(not(any(windows, unix)))]
    pub(super) fn rv_information(_: Handle) -> Result<rv_Info, String> {
        Err("file identity unavailable".to_owned())
    }
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/file_identity.rs"));
