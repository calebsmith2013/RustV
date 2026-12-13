//! Create user-owned files with a protected, inheritable DACL in private SDK directories.
use super::windows_private::{owner_only, with_attributes};
use std::{fs::{self,File,OpenOptions},io::{self,Read,Write},os::windows::{ffi::OsStrExt,fs::{MetadataExt, OpenOptionsExt}}, path::{Path,PathBuf}};
use windows_sys::Win32::Storage::FileSystem::{CreateDirectoryW,FILE_ATTRIBUTE_REPARSE_POINT,FILE_FLAG_OPEN_REPARSE_POINT};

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
pub fn lockfile(path:PathBuf)->io::Result<File> {
    let file=OpenOptions::new().read(true).write(true).create(true).truncate(false)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT).open(&path)?;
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
    let mut temporary=tempfile::NamedTempFile::new_in(parent)?;
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path)?;
    Ok(())
}
pub fn data_home()->io::Result<PathBuf> {
    ["XDG_DATA_HOME","LOCALAPPDATA"].into_iter().find_map(|name|std::env::var_os(name).map(PathBuf::from).filter(|p|p.is_absolute()))
        .ok_or_else(||io::Error::other("an absolute local application data directory is required"))
}
