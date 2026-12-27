//! Private per-user state shared by the SDK timer, vault and game saves.
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub fn data_home() -> io::Result<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|p| PathBuf::from(p).join(".local/share"))
                .filter(|p| p.is_absolute())
        })
        .ok_or_else(|| io::Error::other("an absolute HOME or XDG_DATA_HOME is required"))
}

pub(crate) fn owner_only(metadata: &fs::Metadata) -> bool {
    crate::fs_write::rustv::rv__private_unix(
        metadata.uid().into(),
        crate::unix_process::user().into(),
        metadata.mode().into(),
    )
}

pub fn directory(path: &Path) -> io::Result<()> {
    DirBuilder::new().recursive(true).mode(0o700).create(path)?;
    let m = fs::symlink_metadata(path)?;
    if !m.is_dir() || !owner_only(&m) {
        return Err(io::Error::other(format!(
            "private state requires an owner-only directory: {}",
            path.display()
        )));
    }
    Ok(())
}

pub fn lockfile(path: PathBuf) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(rustv_std::unix::nofollow()?)
        .open(path)
}
pub fn publish(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut file = rustv_temp::NamedFile::new_in(parent)?;
    crate::io::write_buffer(&mut file, data)?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    File::open(parent)?.sync_all()
}

pub fn read_regular(path: &Path, max: usize) -> io::Result<Vec<u8>> {
    let file = rustv_std::unix::open_sample(path)?;
    let m = file.metadata()?;
    if !m.is_file() || !owner_only(&m) {
        return Err(io::Error::other("invalid private data file"));
    }
    let mut bytes = Vec::new();
    crate::io::read_prefix(file, (max + 1) as u64, &mut bytes)?;
    if bytes.len() > max {
        return Err(io::Error::other("private file exceeds size limit"));
    }
    Ok(bytes)
}
