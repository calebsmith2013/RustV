// SPDX-License-Identifier: GPL-3.0-only
//! Open package resources relative to a retained directory handle.
//!
//! This is the sole native FFI module in the stage-zero compiler. It opens
//! one component through a retained parent handle and rejects link metadata.
use std::fs::File;
use std::io;
use std::path::{Component, Path};

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "expected a path inside the package")
}

fn directory(file: File) -> io::Result<File> {
    if !file.metadata()?.is_dir() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "expected a directory"));
    }
    Ok(file)
}

fn regular(file: File) -> io::Result<File> {
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "expected a regular file"));
    }
    Ok(file)
}

/// Pin the canonical package directory while the project is discovered.
pub(crate) fn open_root(path: &Path) -> io::Result<File> {
    platform::open_root(path)
}

/// Resolve only normal child names under the retained package directory.
pub(crate) fn open_under(root: &File, relative: &Path) -> io::Result<File> {
    let parts = relative.components().map(|part| match part {
        Component::Normal(name) => Ok(name),
        _ => Err(invalid()),
    }).collect::<io::Result<Vec<_>>>()?;
    let (last, parents) = parts.split_last().ok_or_else(invalid)?;
    let mut current = root.try_clone()?;
    for name in parents {
        current = directory(platform::open_child(&current, name, true)?)?;
    }
    regular(platform::open_child(&current, last, false)?)
}

/// Compare retained handles, never their potentially replaced pathnames.
pub(crate) fn same_file(left: &File, right: &File) -> io::Result<bool> {
    platform::same_file(left, right)
}

#[cfg(unix)]
mod platform {
    use super::{directory, invalid};
    use std::ffi::{c_char, c_int, CString, OsStr};
    use std::fs::File;
    use std::io;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::OpenOptionsExt;
    use std::path::{Component, Path};
    use std::os::unix::fs::MetadataExt;

    unsafe extern "C" {
        #[cfg_attr(all(target_env = "gnu", target_pointer_width = "32"), link_name = "openat64")]
        fn openat(dir: c_int, path: *const c_char, flags: c_int, ...) -> c_int;
    }

    fn flags() -> io::Result<(i32, i32)> {
        // Mirror core/fs/unix_open.rv::_scoped_flags and _linux_open. These
        // constants must change together when a Unix target ABI is added.
        let (nofollow, nonblock) = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux" | "android" | "l4re", "arm" | "aarch64" | "m68k" | "powerpc" | "powerpc64") => (0x8000, 0x800),
            ("linux" | "android" | "l4re", "mips" | "mips64" | "mips32r6" | "mips64r6") => (0x20000, 0x80),
            ("linux" | "android" | "l4re", "sparc" | "sparc64") => (0x20000, 0x4000),
            ("linux" | "android" | "l4re", "x86" | "x86_64" | "riscv32" | "riscv64" | "loongarch64" | "s390x" | "csky" | "hexagon") => (0x20000, 0x800),
            ("macos" | "ios" | "watchos" | "tvos" | "visionos" | "freebsd" | "netbsd" | "openbsd" | "dragonfly", _) => (0x100, 4),
            ("solaris" | "illumos", _) => (0x20000, 0x80),
            ("aix", _) => (0x1000000, 4),
            ("haiku", _) => (0x80000, 0x80),
            ("hurd", _) => (0x100000, 8),
            ("nto", _) => (0x1000, 0x80),
            ("redox", _) => (0x80000000_u32 as i32, 0x40000),
            ("fuchsia", _) => (0x80, 0x10),
            ("emscripten", _) => (0x20000, 0x800),
            ("rtems" | "vita", _) => (0x100000, 0x40000),
            _ => return Err(io::ErrorKind::Unsupported.into()),
        };
        let (folder, cloexec, path_only) = match std::env::consts::OS {
            "linux" | "android" | "l4re" => {
                if matches!(std::env::consts::ARCH, "sparc" | "sparc64") { (0x10000, 0x400000, 0x1000000) }
                else if nofollow == 0x8000 { (0x4000, 0x80000, 0x200000) }
                else { (0x10000, 0x80000, 0x200000) }
            }
            "macos" | "ios" | "watchos" | "tvos" | "visionos" => (0x100000, 0x1000000, 0),
            "freebsd" => (0x20000, 0x100000, 0),
            "dragonfly" => (0x8000000, 0x20000, 0),
            "openbsd" => (0x20000, 0x10000, 0),
            "netbsd" | "hurd" => (0x200000, 0x400000, 0),
            "solaris" | "illumos" => (0x1000000, 0x800000, 0),
            "aix" => (0x80000, 0x800000, 0),
            "haiku" => (0x200000, 0x40, 0),
            "nto" => (0x100000, 0x2000, 0),
            "redox" => (0x10000000, 0x1000000, 0),
            "fuchsia" => (0x80000, 0x100, 0),
            "emscripten" => (0x10000, 0x80000, 0),
            "rtems" => (0x200000, 0x40000, 0),
            "vita" => (0x200000, 0x80000, 0),
            _ => return Err(io::ErrorKind::Unsupported.into()),
        };
        let common = nofollow | nonblock | cloexec;
        Ok((common | folder | path_only, common))
    }

    pub(super) fn open_root(path: &Path) -> io::Result<File> {
        let (folder, _) = flags()?;
        let mut current = File::options().read(true).custom_flags(folder).open("/")?;
        for part in path.components() {
            match part {
                Component::RootDir => (),
                Component::Normal(name) => current = directory(open_child(&current, name, true)?)?,
                _ => return Err(invalid()),
            }
        }
        if !path.is_absolute() { return Err(invalid()); }
        directory(current)
    }

    pub(super) fn open_child(parent: &File, name: &OsStr, folder: bool) -> io::Result<File> {
        let (dir_flags, file_flags) = flags()?;
        let name = CString::new(name.as_bytes()).map_err(|_| invalid())?;
        // SAFETY: the retained parent and terminated name remain live through
        // openat. The call returns a new descriptor owned by this File.
        let fd = unsafe { openat(parent.as_raw_fd(), name.as_ptr(),
            if folder { dir_flags } else { file_flags }, 0u32) };
        if fd < 0 { return Err(io::Error::last_os_error()); }
        Ok(unsafe { File::from_raw_fd(fd) })
    }

    pub(super) fn same_file(left: &File, right: &File) -> io::Result<bool> {
        let left = left.metadata()?;
        let right = right.metadata()?;
        Ok(left.dev() == right.dev() && left.ino() == right.ino())
    }
}

#[cfg(windows)]
mod platform {
    use super::{directory, invalid};
    use std::ffi::{c_void, OsStr};
    use std::fs::File;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::fs::MetadataExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::path::{Component, Path, PathBuf, Prefix};

    const REPARSE: u32 = 0x400;
    const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    const READ_ATTRIBUTES: u32 = 0x80;
    const TRAVERSE: u32 = 0x20;
    const READ_DATA: u32 = 1;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const SHARE_ALL: u32 = 7;
    const OPEN: u32 = 1;
    const SYNCHRONOUS: u32 = 0x20;
    const OBJ_CASE_INSENSITIVE: u32 = 0x40;
    const OBJ_DONT_REPARSE: u32 = 0x1000;

    #[repr(C)]
    struct UnicodeString { length: u16, maximum_length: u16, buffer: *mut u16 }
    #[repr(C)]
    struct ObjectAttributes {
        length: u32,
        root_directory: *mut c_void,
        object_name: *const UnicodeString,
        attributes: u32,
        security_descriptor: *mut c_void,
        security_quality_of_service: *mut c_void,
    }
    #[repr(C)]
    struct IoStatusBlock { status: usize, information: usize }
    // FILE_ID_INFO from winbase.h preserves ReFS's full 128-bit file ID.
    #[repr(C)]
    struct FileIdInfo { volume_serial: u64, file_id: [u8; 16] }

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtCreateFile(handle: *mut *mut c_void, access: u32,
            attributes: *const ObjectAttributes, status: *mut IoStatusBlock,
            allocation: *const i64, file_attributes: u32, share: u32,
            disposition: u32, options: u32, ea: *const c_void,
            ea_length: u32) -> i32;
        fn RtlNtStatusToDosError(status: i32) -> u32;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(handle: *mut c_void, class: i32,
            information: *mut c_void, length: u32) -> i32;
    }

    fn information(file: &File) -> io::Result<FileIdInfo> {
        let mut result = std::mem::MaybeUninit::<FileIdInfo>::uninit();
        // SAFETY: the output buffer matches FILE_ID_INFO, and the retained
        // handle stays open throughout the call. FileIdInfo is class 0x12.
        if unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), 0x12,
            result.as_mut_ptr().cast(), std::mem::size_of::<FileIdInfo>() as u32) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(unsafe { result.assume_init() })
    }

    pub(super) fn same_file(left: &File, right: &File) -> io::Result<bool> {
        let left = information(left)?;
        let right = information(right)?;
        // Some filesystems cannot provide a useful identifier. Keep those
        // roots separate instead of accidentally reusing another asset.
        Ok(left.file_id != [0; 16] && right.file_id != [0; 16]
            && left.volume_serial == right.volume_serial && left.file_id == right.file_id)
    }

    fn checked(file: &File) -> io::Result<()> {
        if file.metadata()?.file_attributes() & REPARSE != 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "package files cannot be reparse points"));
        }
        Ok(())
    }

    pub(super) fn open_root(path: &Path) -> io::Result<File> {
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else { return Err(invalid()); };
        if !matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)
            | Prefix::UNC(_, _) | Prefix::VerbatimUNC(_, _)) { return Err(invalid()); }
        if !matches!(components.next(), Some(Component::RootDir)) { return Err(invalid()); }
        let volume = PathBuf::from(prefix.as_os_str()).join("\\");
        let raw = volume.as_os_str().encode_wide().collect::<Vec<_>>();
        // NtCreateFile accepts NT DOS-device paths. Start at the drive or
        // share root using NtCreateFile so subsequent RootDirectory handles
        // meet its documented native-handle contract.
        let mut native = "\\??\\".encode_utf16().collect::<Vec<_>>();
        if raw.starts_with(&[b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16]) {
            native.extend_from_slice(&raw[4..]);
        } else if raw.starts_with(&[b'\\' as u16, b'\\' as u16]) {
            native.extend("UNC\\".encode_utf16());
            native.extend_from_slice(&raw[2..]);
        } else {
            native.extend_from_slice(&raw);
        }
        let mut current = directory(open_native(None, &native, true)?)?;
        for part in components {
            let Component::Normal(name) = part else { return Err(invalid()); };
            current = directory(open_child(&current, name, true)?)?;
        }
        Ok(current)
    }

    pub(super) fn open_child(parent: &File, name: &OsStr, folder: bool) -> io::Result<File> {
        // Native relative lookup preserves the parent directory identity even
        // when an attacker renames or replaces its pathname concurrently.
        let wide = name.encode_wide().collect::<Vec<_>>();
        if wide.is_empty() || wide.len() > 32_767 || wide.iter().any(|&c| c == 0 || c == b':' as u16
            || c == b'/' as u16 || c == b'\\' as u16) { return Err(invalid()); }
        open_native(Some(parent), &wide, folder)
    }

    fn open_native(parent: Option<&File>, wide: &[u16], folder: bool) -> io::Result<File> {
        if let Some(parent) = parent { checked(parent)?; }
        let bytes = wide.len().checked_mul(2).filter(|&n| n <= u16::MAX as usize).ok_or_else(invalid)?;
        let name = UnicodeString { length: bytes as u16, maximum_length: bytes as u16,
            buffer: wide.as_ptr() as *mut u16 };
        let attributes = ObjectAttributes {
            length: std::mem::size_of::<ObjectAttributes>() as u32,
            root_directory: parent.map_or(std::ptr::null_mut(), |file| file.as_raw_handle()), object_name: &name,
            // The trusted DOS drive mapping may itself be an NT object link.
            // Apply DONT_REPARSE only after opening its volume/share root.
            attributes: OBJ_CASE_INSENSITIVE | if parent.is_some() { OBJ_DONT_REPARSE } else { 0 },
            security_descriptor: std::ptr::null_mut(),
            security_quality_of_service: std::ptr::null_mut(),
        };
        let mut result = std::ptr::null_mut();
        let mut status = IoStatusBlock { status: 0, information: 0 };
        // SAFETY: every pointer refers to live storage and the parent handle
        // remains open. FILE_OPEN_REPARSE_POINT returns the child itself.
        let code = unsafe { NtCreateFile(&mut result,
            READ_ATTRIBUTES | SYNCHRONIZE | if folder { TRAVERSE } else { READ_DATA },
            &attributes, &mut status, std::ptr::null(), 0, SHARE_ALL, OPEN,
            SYNCHRONOUS | OPEN_REPARSE_POINT, std::ptr::null(), 0) };
        if code < 0 {
            return Err(io::Error::from_raw_os_error(unsafe { RtlNtStatusToDosError(code) } as i32));
        }
        if result.is_null() {
            return Err(io::Error::new(io::ErrorKind::Other, "NtCreateFile returned no handle"));
        }
        // SAFETY: NtCreateFile returned a fresh owned handle on success.
        let file = unsafe { File::from_raw_handle(result) };
        if let Some(parent) = parent { checked(parent)?; }
        checked(&file)?;
        Ok(file)
    }
}

#[cfg(not(any(unix, windows)))]
mod platform {
    use std::{ffi::OsStr, fs::File, io, path::Path};
    pub(super) fn open_root(_: &Path) -> io::Result<File> { Err(io::ErrorKind::Unsupported.into()) }
    pub(super) fn open_child(_: &File, _: &OsStr, _: bool) -> io::Result<File> {
        Err(io::ErrorKind::Unsupported.into())
    }
    pub(super) fn same_file(_: &File, _: &File) -> io::Result<bool> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::{open_root, open_under, same_file};
    use std::{fs, io, path::Path};

    #[cfg(unix)]
    #[test]
    fn retained_root_and_ancestor_ignore_path_replacement() -> io::Result<()> {
        use std::os::unix::fs::symlink;
        let base = std::env::temp_dir().join(format!("rustv-bundle-scope-{}", std::process::id()));
        fs::create_dir(&base)?;
        let result = (|| {
            let root = base.join("package");
            let outside = base.join("outside");
            fs::create_dir(&root)?;
            fs::create_dir(root.join("assets"))?;
            fs::create_dir(&outside)?;
            fs::write(root.join("assets/data"), b"public")?;
            fs::write(outside.join("data"), b"secret")?;
            let pinned = open_root(&root.canonicalize()?)?;
            fs::rename(root.join("assets"), root.join("saved"))?;
            symlink(&outside, root.join("assets"))?;
            assert!(open_under(&pinned, Path::new("assets/data")).is_err());
            assert_eq!(fs::read(root.join("saved/data"))?, b"public");
            fs::rename(&root, base.join("moved"))?;
            symlink(&outside, &root)?;
            use std::io::Read;
            let mut bytes = Vec::new();
            open_under(&pinned, Path::new("saved/data"))?.read_to_end(&mut bytes)?;
            assert_eq!(bytes, b"public");
            Ok::<(), io::Error>(())
        })();
        fs::remove_dir_all(&base)?;
        result
    }

    #[test]
    fn rejects_parent_components() -> io::Result<()> {
        let root = open_root(&std::env::current_dir()?.canonicalize()?)?;
        assert!(open_under(&root, Path::new("../outside")).is_err());
        Ok(())
    }

    #[test]
    fn compares_retained_directory_handles() -> io::Result<()> {
        let base = std::env::temp_dir().join(format!("rustv-scope-identity-{}", std::process::id()));
        fs::create_dir(&base)?;
        let result = (|| {
            let first = base.join("first");
            let second = base.join("second");
            fs::create_dir(&first)?;
            fs::create_dir(&second)?;
            let root = open_root(&first.canonicalize()?)?;
            assert!(same_file(&root, &open_root(&first.canonicalize()?)?)?);
            assert!(!same_file(&root, &open_root(&second.canonicalize()?)?)?);
            Ok::<(), io::Error>(())
        })();
        fs::remove_dir_all(&base)?;
        result
    }

    #[cfg(windows)]
    #[test]
    fn windows_junction_is_not_a_package_ancestor() -> io::Result<()> {
        use std::io::Read;
        let base = std::env::temp_dir().join(format!("rustv-bundle-junction-{}", std::process::id()));
        fs::create_dir(&base)?;
        let result = (|| {
            let package = base.join("package");
            let outside = base.join("outside");
            fs::create_dir(&package)?;
            fs::create_dir(&outside)?;
            fs::write(package.join("normal"), b"public")?;
            fs::write(outside.join("normal"), b"secret")?;
            let pinned = open_root(&package.canonicalize()?)?;
            let mut bytes = Vec::new();
            open_under(&pinned, Path::new("normal"))?.read_to_end(&mut bytes)?;
            assert_eq!(bytes, b"public");
            let link = package.join("assets");
            let status = std::process::Command::new("cmd")
                .arg("/C").arg("mklink").arg("/J").arg(&link).arg(&outside).status()?;
            assert!(status.success());
            assert!(open_under(&pinned, Path::new("assets/normal")).is_err());
            fs::remove_dir(link)?;
            Ok::<(), io::Error>(())
        })();
        fs::remove_dir_all(&base)?;
        result
    }
}
