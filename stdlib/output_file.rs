use std::{io, path::Path};

/// Create an exclusive temporary file using the requested mode and the caller's umask.
pub fn temporary(directory: &Path, mode: u64) -> io::Result<tempfile::NamedTempFile> {
    if mode > 0o777 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid file mode",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tempfile::Builder::new()
            .permissions(std::fs::Permissions::from_mode(mode as u32))
            .tempfile_in(directory)
    }
    #[cfg(not(unix))]
    tempfile::NamedTempFile::new_in(directory)
}
