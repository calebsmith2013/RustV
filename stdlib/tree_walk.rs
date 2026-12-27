// SPDX-License-Identifier: GPL-3.0-only
// Host directory streams for the shared RustV tree cursor.
mod host {
    use super::rustv::rv_Node;
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::{Arc, Mutex},
    };

    pub(crate) type Reader = Arc<Mutex<fs::ReadDir>>;

    pub(super) fn rv_label(name: PathBuf) -> String {
        name.to_string_lossy().into_owned()
    }

    fn link(info: &fs::Metadata) -> bool {
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
            info.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        }
        #[cfg(not(windows))]
        info.is_symlink()
    }

    fn failure(path: &Path, error: std::io::Error) -> String {
        format!("IO error for operation on {}: {error}", path.display())
    }

    pub(super) fn rv_status(name: PathBuf) -> Result<rv_Node, String> {
        let info = fs::symlink_metadata(&name).map_err(|e| failure(&name, e))?;
        Ok(rv_Node(name, info.is_dir(), info.is_file(), link(&info)))
    }

    pub(super) fn rv_open_folder(name: PathBuf) -> Result<Reader, String> {
        // Buffered entries may be stale by the time we need their stream.
        let info = fs::symlink_metadata(&name).map_err(|e| failure(&name, e))?;
        if !info.is_dir() || link(&info) {
            return Err(format!("directory changed: {}", name.display()));
        }
        let entries = fs::read_dir(&name).map_err(|e| failure(&name, e))?;
        Ok(Arc::new(Mutex::new(entries)))
    }

    pub(super) fn rv_child(reader: Reader) -> Result<Option<rv_Node>, String> {
        let mut stream = reader.lock().map_err(|_| "directory stream unavailable")?;
        let Some(item) = stream.next() else {
            return Ok(None);
        };
        let entry = item.map_err(|e| e.to_string())?;
        let name = entry.path();
        #[cfg(windows)]
        let (kind, is_link) = {
            let info = entry.metadata().map_err(|e| failure(&name, e))?;
            (info.file_type(), link(&info))
        };
        #[cfg(not(windows))]
        let (kind, is_link) = {
            let kind = entry.file_type().map_err(|e| failure(&name, e))?;
            (kind, kind.is_symlink())
        };
        Ok(Some(rv_Node(name, kind.is_dir(), kind.is_file(), is_link)))
    }
}

// A trailing slash on Unix causes the metadata query to resolve the
// last component. Remove it before checking for a final symbolic link.
pub(crate) fn root_name(name: std::path::PathBuf) -> std::path::PathBuf {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let mut bytes = name.into_os_string().into_vec();
        if let Some(end) = bytes.iter().rposition(|&byte| byte != b'/') {
            bytes.truncate(end + 1);
        }
        std::ffi::OsString::from_vec(bytes).into()
    }
    #[cfg(not(unix))]
    name
}

include!(concat!(env!("RUSTV_CORE_DIR"), "/tree_walk.rs"));
