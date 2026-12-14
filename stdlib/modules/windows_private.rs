//! Windows primitives for private SDK data.
use std::{ffi::c_void, io, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree},
    Security::{self as sec, Authorization as auth},
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

struct LocalAllocation(*mut c_void);
impl Drop for LocalAllocation {
    fn drop(&mut self) { unsafe { LocalFree(self.0); } }
}

pub(crate) fn user_sid() -> io::Result<String> {
    // GetTokenInformation writes a TOKEN_USER and its SID into one aligned buffer.
    unsafe {
        let mut token = ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), sec::TOKEN_QUERY, &mut token) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut bytes = 0;
        sec::GetTokenInformation(token, sec::TokenUser, ptr::null_mut(), 0, &mut bytes);
        let mut data = vec![0usize; (bytes as usize).div_ceil(size_of::<usize>())];
        let ok = sec::GetTokenInformation(token, sec::TokenUser, data.as_mut_ptr().cast(), bytes, &mut bytes);
        let err = io::Error::last_os_error();
        CloseHandle(token);
        if ok == 0 { return Err(err); }
        let record = &*data.as_ptr().cast::<sec::TOKEN_USER>();
        sid_text(record.User.Sid)
    }
}

unsafe fn sid_text(sid: sec::PSID) -> io::Result<String> {
    let mut buf = ptr::null_mut();
    if auth::ConvertSidToStringSidW(sid, &mut buf) == 0 { return Err(io::Error::last_os_error()); }
    let _allocation = LocalAllocation(buf.cast());
    let mut len = 0;
    while *buf.add(len) != 0 { len += 1; }
    String::from_utf16(std::slice::from_raw_parts(buf, len)).map_err(io::Error::other)
}

pub fn owner_only(path: &Path) -> io::Result<bool> {
    let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let current = user_sid()?;
    unsafe {
        let (mut owner, mut acl, mut descriptor) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
        let code = auth::GetNamedSecurityInfoW(name.as_ptr(), auth::SE_FILE_OBJECT,
            sec::OWNER_SECURITY_INFORMATION | sec::DACL_SECURITY_INFORMATION, &mut owner,
            ptr::null_mut(), &mut acl, ptr::null_mut(), &mut descriptor);
        if code != 0 { return Err(io::Error::from_raw_os_error(code as i32)); }
        let _descriptor = LocalAllocation(descriptor);
        if owner.is_null() || acl.is_null() || sid_text(owner)? != current { return Ok(false); }
        for index in 0..(*acl).AceCount {
            let mut ace = ptr::null_mut();
            if sec::GetAce(acl, u32::from(index), &mut ace) == 0 { return Err(io::Error::last_os_error()); }
            let header = &*ace.cast::<sec::ACE_HEADER>();
            // ACCESS_DENIED_ACE_TYPE (1) grants no rights. Reject every unfamiliar grant type.
            if header.AceType == 1 { continue; }
            if header.AceType != 0 { return Ok(false); }
            let allowed = ace.cast::<sec::ACCESS_ALLOWED_ACE>();
            let sid = ptr::addr_of_mut!((*allowed).SidStart).cast();
            if sec::EqualSid(sid, owner) == 0 && sec::IsWellKnownSid(sid, sec::WinLocalSystemSid) == 0
                && sec::IsWellKnownSid(sid, sec::WinBuiltinAdministratorsSid) == 0 { return Ok(false); }
        }
    }
    Ok(true)
}

pub fn with_attributes<T>(operation: impl FnOnce(&mut sec::SECURITY_ATTRIBUTES) -> io::Result<T>) -> io::Result<T> {
    let user = user_sid()?;
    let sddl = format!("O:{user}D:P(A;OICI;GA;;;{user})");
    let encoded: Vec<_> = sddl.encode_utf16().chain([0]).collect();
    unsafe {
        let mut descriptor = ptr::null_mut();
        if auth::ConvertStringSecurityDescriptorToSecurityDescriptorW(encoded.as_ptr(), auth::SDDL_REVISION_1, &mut descriptor, ptr::null_mut()) == 0 {
            return Err(io::Error::last_os_error());
        }
        let _owned = LocalAllocation(descriptor);
        let mut attributes = sec::SECURITY_ATTRIBUTES { nLength: size_of::<sec::SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: descriptor, bInheritHandle: 0 };
        operation(&mut attributes)
    }
}

pub fn owned_pipe(handle: windows_sys::Win32::Foundation::HANDLE) -> io::Result<bool> {
    let current = user_sid()?;
    unsafe {
        let (mut owner, mut descriptor) = (ptr::null_mut(), ptr::null_mut());
        let code = auth::GetSecurityInfo(handle, auth::SE_FILE_OBJECT, sec::OWNER_SECURITY_INFORMATION,
            &mut owner, ptr::null_mut(), ptr::null_mut(), ptr::null_mut(), &mut descriptor);
        if code != 0 { return Err(io::Error::from_raw_os_error(code as i32)); }
        let _owned = LocalAllocation(descriptor);
        Ok(!owner.is_null() && sid_text(owner)? == current)
    }
}

#[cfg(feature = "full")]
pub fn protect(data:&[u8], encrypt:bool)->io::Result<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    let n=u32::try_from(data.len()).map_err(io::Error::other)?;
    let input=CRYPT_INTEGER_BLOB {cbData:n,pbData:data.as_ptr().cast_mut()};
    unsafe {
        let mut result=CRYPT_INTEGER_BLOB::default();
        let ok=if encrypt {
            CryptProtectData(&input,ptr::null(),ptr::null(),ptr::null(),ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut result)
        } else {
            CryptUnprotectData(&input,ptr::null_mut(),ptr::null(),ptr::null(),ptr::null(),CRYPTPROTECT_UI_FORBIDDEN,&mut result)
        };
        if ok==0 { return Err(io::Error::last_os_error()); }
        let _owned=LocalAllocation(result.pbData.cast());
        Ok(std::slice::from_raw_parts(result.pbData,result.cbData as usize).to_owned())
    }
}
