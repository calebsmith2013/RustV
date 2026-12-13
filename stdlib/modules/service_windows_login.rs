//! Per-user Windows login activation through a real Startup shortcut. The timer runs in RustV.
use super::*;
use std::{ffi::OsStr,os::windows::ffi::OsStrExt};
use windows::{core::{Interface,PCWSTR},Win32::{Foundation::RPC_E_CHANGED_MODE,
    UI::Shell::{IShellLinkW,ShellLink},System::Com::{CoCreateInstance,CoInitializeEx,CoUninitialize,IPersistFile,CLSCTX_INPROC_SERVER,COINIT_APARTMENTTHREADED,STGM_READ}}};

pub(super) fn login_path(name:&str)->io::Result<PathBuf> {
    let appdata=std::env::var_os("APPDATA").map(PathBuf::from).filter(|p|p.is_absolute())
        .ok_or_else(||io::Error::other("Startup activation requires an absolute APPDATA"))?;
    Ok(appdata.join("Microsoft/Windows/Start Menu/Programs/Startup").join(format!("RustV {name}.lnk")))
}
pub(super) fn prepare_login(file:&Path)->io::Result<()> {
    fs::create_dir_all(file.parent().ok_or(io::ErrorKind::InvalidInput)?)
}
fn wide(s:&OsStr)->Vec<u16>{s.encode_wide().chain([0]).collect()}
fn with_link<T>(action:impl FnOnce(&IShellLinkW,&IPersistFile)->windows::core::Result<T>)->io::Result<T>{
    struct Apartment(bool);
    impl Drop for Apartment{fn drop(&mut self){if self.0 {unsafe{CoUninitialize()}}}}
    unsafe {
        let status=CoInitializeEx(None,COINIT_APARTMENTTHREADED);
        if status!=RPC_E_CHANGED_MODE {status.ok().map_err(io::Error::other)?;}
        let _apartment=Apartment(status.is_ok());
        let link:IShellLinkW=CoCreateInstance(&ShellLink,None,CLSCTX_INPROC_SERVER).map_err(io::Error::other)?;
        let persist=link.cast().map_err(io::Error::other)?;
        action(&link,&persist).map_err(io::Error::other)
    }
}
pub(super) fn login_file(file:&Path,name:&str)->io::Result<Option<Vec<u8>>> {
    let meta=match fs::symlink_metadata(file){Err(e) if e.kind()==io::ErrorKind::NotFound=>return Ok(None),r=>r?};
    if !meta.is_file()||meta.len()>65536{return Err(io::Error::new(io::ErrorKind::AlreadyExists,"unexpected Startup file"));}
    let encoded=wide(file.as_os_str());
    let valid=with_link(|link,persist| unsafe {
        persist.Load(PCWSTR(encoded.as_ptr()),STGM_READ)?;
        let mut buf=[0;256];link.GetDescription(&mut buf)?;
        Ok(String::from_utf16_lossy(&buf[..buf.iter().position(|v|*v==0).unwrap_or(buf.len())])==format!("RustV SDK timer {name}"))
    }).unwrap_or(false);
    if !valid{return Err(io::Error::new(io::ErrorKind::AlreadyExists,"unrelated Startup shortcut"));}
    fs::read(file).map(Some)
}
// CommandLineToArgvW quoting, including trailing backslashes and literal quotes.
fn quoted(arg:&OsStr)->Vec<u16> {
    let mut out=vec![34];let mut slashes=0;
    for unit in arg.encode_wide(){
        if unit==92 {slashes+=1;continue;}
        out.extend(std::iter::repeat_n(92,if unit==34{slashes*2+1}else{slashes}));
        out.push(unit);slashes=0;
    }
    out.extend(std::iter::repeat_n(92,slashes*2));out.push(34);out
}
pub(super) fn login_contents(root:&Path,exe:&Path,name:&str,args:RvList<PathBuf>)->io::Result<Vec<u8>> {
    let temp=tempfile::tempdir_in(root)?;
    let file=temp.path().join("startup.lnk");let dest=wide(file.as_os_str());let target=wide(exe.as_os_str());
    let desc=wide(OsStr::new(&format!("RustV SDK timer {name}")));
    let mut argv=Vec::new();
    for arg in args.elements(){if !argv.is_empty(){argv.push(32);}argv.extend(quoted(arg.as_os_str()));}
    argv.push(0);
    with_link(|link,persist|unsafe{
        link.SetPath(PCWSTR(target.as_ptr()))?;
        link.SetDescription(PCWSTR(desc.as_ptr()))?;
        link.SetArguments(PCWSTR(argv.as_ptr()))?;
        persist.Save(PCWSTR(dest.as_ptr()),true)
    })?;
    fs::read(file)
}
