// SPDX-License-Identifier: GPL-3.0-only
//! The per-user shortcut for timers installed with login activation.
use super::*;
use std::os::windows::ffi::OsStrExt;

#[path = "service_shell.rs"]
mod shell;

pub(super) fn login_path(name: &str) -> io::Result<PathBuf> {
    let appdata = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("Startup activation requires an absolute APPDATA"))?;
    Ok(appdata
        .join("Microsoft/Windows/Start Menu/Programs/Startup")
        .join(format!("RustV {name}.lnk")))
}

pub(super) fn prepare_login(file: &Path) -> io::Result<()> {
    fs::create_dir_all(file.parent().ok_or(io::ErrorKind::InvalidInput)?)
}

pub(super) fn login_file(file: &Path, name: &str) -> io::Result<Option<Vec<u8>>> {
    let metadata = match fs::symlink_metadata(file) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        result => result?,
    };
    rustv::rv__shortcut_check(metadata.is_file(), metadata.len(), name.to_owned(), || {
        shell::description(file).ok()
    })
    .map_err(|message| io::Error::new(io::ErrorKind::AlreadyExists, message))?;
    fs::read(file).map(Some)
}

pub(super) fn login_contents(
    root: &Path,
    exe: &Path,
    name: &str,
    args: RvList<PathBuf>,
) -> io::Result<Vec<u8>> {
    let temp = rustv_temp::Entry::directory(root, ".tmp")?;
    let file = temp.path().join("startup.lnk");
    let description = rustv::rv__shortcut_description(name.to_owned());
    let units = args
        .elements()
        .map(|arg| rustv::RvList::new(arg.as_os_str().encode_wide().collect()));
    let argv = rustv::rv__shortcut_args(rustv::RvList::new(units.collect()))
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
    shell::save(&file, exe, &description, argv.as_slice())?;
    fs::read(file)
}
