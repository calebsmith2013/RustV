//! Create user-owned files with a protected, inheritable DACL in private SDK directories.
use super::windows_private::{owner_only, wide_path, with_attributes, SecurityAttributes};
use crate::fs_write::rustv::rv__private_entry;
use std::{
    ffi::c_void,
    fs::{self, File, OpenOptions},
    io,
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::FromRawHandle,
    },
    path::{Path, PathBuf},
};

const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_SHARE_READ_WRITE_DELETE: u32 = 7;
const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const CREATE_NEW: u32 = 1;
const OPEN_ALWAYS: u32 = 4;
const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateDirectoryW(name: *const u16, attributes: *const SecurityAttributes) -> i32;
    fn CreateFileW(
        name: *const u16,
        access: u32,
        sharing: u32,
        attributes: *const SecurityAttributes,
        disposition: u32,
        flags: u32,
        template: *mut c_void,
    ) -> *mut c_void;
}

pub fn directory(path: &Path) -> io::Result<()> {
    if !path.exists() {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let encoded = wide_path(path)?;
        with_attributes(|attributes| {
            // SAFETY: both the descriptor and the NUL-terminated path
            // remain live until the directory operation returns.
            if unsafe { CreateDirectoryW(encoded.as_ptr(), attributes) } == 0 {
                let error = io::Error::last_os_error();
                if error.kind() != io::ErrorKind::AlreadyExists {
                    return Err(error);
                }
            }
            Ok(())
        })?;
    }
    let m = fs::symlink_metadata(path)?;
    if !rv__private_entry(m.is_dir(), m.file_attributes().into()) || !owner_only(path)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "expected a private user-owned directory",
        ));
    }
    Ok(())
}

fn regular(path: &Path, file: &File) -> io::Result<()> {
    let m = file.metadata()?;
    if !rv__private_entry(m.is_file(), m.file_attributes().into()) || !owner_only(path)? {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "expected a private user-owned regular file",
        ));
    }
    Ok(())
}
// Inheriting the directory's DACL does not select the owner. Elevated
// processes can otherwise create files owned by the Administrators group.
// Set both on creation, preserving the descriptor of an existing lock.
fn private_file(path: &Path, disposition: u32) -> io::Result<File> {
    let encoded = wide_path(path)?;
    with_attributes(|attributes| {
        // SAFETY: the descriptor and UTF-16 path outlive this call.
        // Sharing delete access allows an open temporary file to be renamed.
        let handle = unsafe {
            CreateFileW(
                encoded.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ_WRITE_DELETE,
                attributes,
                disposition,
                FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateFileW transfers ownership of a valid handle to the caller.
        Ok(unsafe { File::from_raw_handle(handle) })
    })
}

pub fn lockfile(path: PathBuf) -> io::Result<File> {
    let file = private_file(&path, OPEN_ALWAYS)?;
    regular(&path, &file)?;
    Ok(file)
}
pub fn read_regular(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    regular(path, &file)?;
    let mut bytes = Vec::new();
    crate::io::read_prefix(file, (max + 1) as u64, &mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other("private file exceeds size limit"));
    }
    Ok(bytes)
}
pub fn publish(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut temporary =
        rustv_temp::NamedFile::with_opener(parent, |p| private_file(p, CREATE_NEW))?;
    regular(temporary.path(), temporary.as_file())?;
    crate::io::write_buffer(&mut temporary, bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}
pub fn data_home() -> io::Result<PathBuf> {
    crate::fs_write::rustv::rv__private_windows_home(
        |key| std::env::var_os(key).map(PathBuf::from),
        |path| path.is_absolute(),
    )
    .ok_or_else(|| io::Error::other("an absolute local application data directory is required"))
}
