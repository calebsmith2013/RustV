//! Windows primitives for private SDK data and authenticated messages.
use std::{ffi::c_void, io, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::{CloseHandle, LocalFree},
    Security::{self as sec, Authorization as auth, Cryptography as crypto},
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

pub fn decrypt(key: &[u8], nonce: &[u8], aad: &[u8], ciphertext: &[u8], tag: &[u8]) -> Result<Vec<u8>, String> {
    use crypto::*;
    fn checked(status: i32) -> Result<(), String> {
        if status < 0 { Err(format!("Windows AES-GCM error {status:#x}")) } else { Ok(()) }
    }
    struct Algorithm(BCRYPT_ALG_HANDLE);
    impl Drop for Algorithm { fn drop(&mut self) { unsafe { BCryptCloseAlgorithmProvider(self.0, 0); } } }
    struct Key(BCRYPT_KEY_HANDLE);
    impl Drop for Key { fn drop(&mut self) { unsafe { BCryptDestroyKey(self.0); } } }
    let encrypted_len = u32::try_from(ciphertext.len()).map_err(|_| "ciphertext exceeds 4 GiB")?;
    let aad_len = u32::try_from(aad.len()).map_err(|_| "associated data exceeds 4 GiB")?;
    if key.len()!=32 || nonce.len()!=12 || tag.len()!=16 { return Err("invalid AES-256-GCM parameters".into()); }
    // The caller retains exclusive local buffers wherever BCrypt's interface takes a mutable pointer.
    unsafe {
        let mut algorithm = ptr::null_mut();
        checked(BCryptOpenAlgorithmProvider(&mut algorithm, BCRYPT_AES_ALGORITHM, ptr::null(), 0))?;
        let algorithm = Algorithm(algorithm);
        checked(BCryptSetProperty(algorithm.0, BCRYPT_CHAINING_MODE, BCRYPT_CHAIN_MODE_GCM.cast(), ("ChainingModeGCM".len() as u32 + 1)*2, 0))?;
        let mut aes = ptr::null_mut();
        checked(BCryptGenerateSymmetricKey(algorithm.0, &mut aes, ptr::null_mut(), 0, key.as_ptr(), 32, 0))?;
        let aes = Key(aes);
        let (mut nonce, mut aad, mut tag) = (nonce.to_vec(), aad.to_vec(), tag.to_vec());
        let info = BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO {
            cbSize: size_of::<BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO>() as u32, dwInfoVersion: BCRYPT_AUTHENTICATED_CIPHER_MODE_INFO_VERSION,
            pbNonce: nonce.as_mut_ptr(), cbNonce: 12, pbAuthData: aad.as_mut_ptr(), cbAuthData: aad_len,
            pbTag: tag.as_mut_ptr(), cbTag: 16, ..Default::default()
        };
        let mut plain = vec![0; ciphertext.len().max(1)];
        let mut written = 0;
        checked(BCryptDecrypt(aes.0, ciphertext.as_ptr(), encrypted_len, ptr::from_ref(&info).cast(),
            ptr::null_mut(), 0, plain.as_mut_ptr(), encrypted_len, &mut written, 0))
            .map_err(|_| "AES-256-GCM authentication failed")?;
        plain.truncate(written as usize);
        Ok(plain)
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

pub fn protect(data:&[u8], encrypt:bool)->io::Result<Vec<u8>> {
    use crypto::{CryptProtectData, CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB};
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
