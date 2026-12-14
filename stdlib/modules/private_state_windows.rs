//! Create user-owned files with a protected, inheritable DACL in private SDK directories.
use super::windows_private::{owner_only, with_attributes};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},os::windows::{ffi::OsStrExt,fs::{MetadataExt, OpenOptionsExt}}, path::{Path,PathBuf}};
use std::os::windows::io::FromRawHandle;
use windows_sys::Win32::{
    Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE},
    Storage::FileSystem::{
        CreateDirectoryW, CreateFileW, CREATE_NEW, FILE_ATTRIBUTE_REPARSE_POINT,
        FILE_CREATION_DISPOSITION, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE,
        FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_ALWAYS,
    },
};

pub fn directory(path:&Path)->io::Result<()> {
    if !path.exists() {
        if let Some(parent)=path.parent() { if !parent.as_os_str().is_empty() {fs::create_dir_all(parent)?;} }
        let encoded:Vec<_>=path.as_os_str().encode_wide().chain([0]).collect();
        with_attributes(|attributes| {
            if unsafe {CreateDirectoryW(encoded.as_ptr(),attributes)}==0 {
                let error=io::Error::last_os_error();
                if error.kind()!=io::ErrorKind::AlreadyExists{return Err(error);}
            }
            Ok(())
        })?;
    }
    let m=fs::symlink_metadata(path)?;
    if !m.is_dir() || m.file_attributes()&FILE_ATTRIBUTE_REPARSE_POINT!=0 || !owner_only(path)? {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied,"expected a private user-owned directory"));
    }
    Ok(())
}

fn regular(path:&Path,file:&File)->io::Result<()> {
    let m=file.metadata()?;
    if !m.is_file()||m.file_attributes()&FILE_ATTRIBUTE_REPARSE_POINT!=0||!owner_only(path)? {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied,"expected a private user-owned regular file"));
    }
    Ok(())
}
// Inheriting the directory's DACL does not select the owner. Elevated
// processes can otherwise create files owned by the Administrators group.
// Set both on creation, preserving the descriptor of an existing lock.
fn private_file(path: &Path, disposition: FILE_CREATION_DISPOSITION) -> io::Result<File> {
    let mut encoded: Vec<_> = path.as_os_str().encode_wide().collect();
    if encoded.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    encoded.push(0);
    with_attributes(|attributes| {
        // The descriptor and UTF-16 path outlive this synchronous call.
        // Sharing delete access allows an open temporary file to be renamed.
        let handle = unsafe {
            CreateFileW(
                encoded.as_ptr(), GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                attributes, disposition, FILE_FLAG_OPEN_REPARSE_POINT, std::ptr::null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // CreateFileW transfers ownership of a valid handle to the caller.
        Ok(unsafe { File::from_raw_handle(handle) })
    })
}

pub fn lockfile(path:PathBuf)->io::Result<File> {
    let file = private_file(&path, OPEN_ALWAYS)?;
    regular(&path,&file)?;
    Ok(file)
}
pub fn read_regular(path:&Path,max:usize)->io::Result<Vec<u8>> {
    let file=OpenOptions::new().read(true).custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(path)?;
    regular(path,&file)?;
    let mut bytes=Vec::new();
    file.take((max+1) as u64).read_to_end(&mut bytes)?;
    if bytes.len()>max{return Err(io::Error::other("private file exceeds size limit"));}
    Ok(bytes)
}
pub fn publish(path:&Path,bytes:&[u8])->io::Result<()> {
    let parent=path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut temporary = tempfile::Builder::new().make_in(parent, |p| private_file(p, CREATE_NEW))?;
    regular(temporary.path(), temporary.as_file())?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}
pub fn data_home()->io::Result<PathBuf> {
    ["XDG_DATA_HOME","LOCALAPPDATA"].into_iter().find_map(|name|std::env::var_os(name).map(PathBuf::from).filter(|p|p.is_absolute()))
        .ok_or_else(||io::Error::other("an absolute local application data directory is required"))
}
