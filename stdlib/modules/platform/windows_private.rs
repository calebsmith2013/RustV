// SPDX-License-Identifier: GPL-3.0-only
//! Windows handles and descriptors for private SDK files and local pipes.
#[path = "windows_security.rs"]
mod system;

use crate::fs_write::rustv;
use std::{
    io,
    os::windows::{ffi::OsStrExt, io::AsRawHandle},
    path::Path,
    ptr,
};
pub(crate) use system::SecurityAttributes;
use system::*;

struct LocalAllocation(Raw);

impl Drop for LocalAllocation {
    fn drop(&mut self) {
        // SAFETY: this guard owns one allocation returned by a Windows API.
        unsafe {
            LocalFree(self.0);
        }
    }
}

pub(super) fn wide_path(path: &Path) -> io::Result<Vec<u16>> {
    let mut name: Vec<_> = path.as_os_str().encode_wide().collect();
    if name.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    name.push(0);
    Ok(name)
}

pub(crate) fn user_sid() -> io::Result<String> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    let mut token = ptr::null_mut();
    // SAFETY: request query access to the current process only. Success
    // transfers a new, closeable handle to the guard.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut size = 0;
    // SAFETY: null storage and zero capacity request the required size.
    unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            ptr::null_mut(),
            0,
            &mut size,
        );
    }
    if size < size_of::<TokenUser>() as u32 {
        return Err(io::Error::last_os_error());
    }
    let capacity = size;
    let mut words = vec![0usize; (capacity as usize).div_ceil(size_of::<usize>())];
    // SAFETY: the buffer has pointer alignment and capacity bytes for the
    // TOKEN_USER and the SID. Its contents stay live through conversion.
    unsafe {
        if GetTokenInformation(
            token.as_raw_handle(),
            TOKEN_USER,
            words.as_mut_ptr().cast(),
            capacity,
            &mut size,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        if size > capacity || size < size_of::<TokenUser>() as u32 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        sid_text((*words.as_ptr().cast::<TokenUser>()).sid)
    }
}

// SAFETY: sid must come from a live access token or security descriptor.
unsafe fn sid_text(sid: Raw) -> io::Result<String> {
    if sid.is_null() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut text = ptr::null_mut();
    if unsafe { ConvertSidToStringSidW(sid, &mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let _allocation = LocalAllocation(text.cast());
    // SAFETY: on success the OS supplies a NUL-terminated wide string.
    let mut len = 0;
    unsafe {
        while *text.add(len) != 0 {
            len += 1;
        }
        String::from_utf16(std::slice::from_raw_parts(text, len)).map_err(io::Error::other)
    }
}

// SAFETY: the entry and owner must belong to the live descriptor.
// Only ordinary allowed entries place a SID after the header and mask.
unsafe fn grant_owner(entry: *const Ace, owner: Raw) -> (bool, bool, bool) {
    let size = usize::from(unsafe { (*entry).size });
    if unsafe { (*entry).kind } != 0 || size < 16 {
        return (false, false, false);
    }
    // SAFETY: the SID header occupies bytes 8..16. Check the reported
    // sub-authority count before asking Windows to interpret its contents.
    unsafe {
        let address = entry.cast::<u8>().add(8);
        if 16 + usize::from(*address.add(1)) * 4 > size {
            return (false, false, false);
        }
        let sid = address.cast_mut().cast();
        if IsValidSid(sid) == 0 {
            return (false, false, false);
        }
        (
            EqualSid(sid, owner) != 0,
            IsWellKnownSid(sid, LOCAL_SYSTEM) != 0,
            IsWellKnownSid(sid, ADMINISTRATORS) != 0,
        )
    }
}

pub fn owner_only(path: &Path) -> io::Result<bool> {
    let name = wide_path(path)?;
    let current = user_sid()?;
    let (mut owner, mut acl, mut descriptor) = (ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
    // SAFETY: the path is NUL terminated and outputs are writable. Both
    // the owner and ACL point into the returned descriptor. Keep it alive
    // until all entries and principal identifiers have been examined.
    unsafe {
        let code = GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            &mut acl,
            ptr::null_mut(),
            &mut descriptor,
        );
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let _descriptor = LocalAllocation(descriptor);
        if owner.is_null() || acl.is_null() || sid_text(owner)? != current {
            return Ok(false);
        }
        for index in 0..(*acl).count {
            let mut entry = ptr::null_mut();
            if GetAce(acl, u32::from(index), &mut entry) == 0 {
                return Err(io::Error::last_os_error());
            }
            let entry = entry.cast::<Ace>();
            if !rustv::rv__private_grant((*entry).kind.into(), || grant_owner(entry, owner)) {
                return Ok(false);
            }
        }
    }
    Ok(true)
}

pub fn with_attributes<T>(
    operation: impl FnOnce(&mut SecurityAttributes) -> io::Result<T>,
) -> io::Result<T> {
    let sddl = rustv::rv__private_descriptor(user_sid()?);
    let encoded: Vec<_> = sddl.encode_utf16().chain([0]).collect();
    let mut descriptor = ptr::null_mut();
    // SAFETY: the text is NUL terminated and the descriptor pointer is
    // writable. The descriptor lives until the synchronous call returns.
    if unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            encoded.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let _owned = LocalAllocation(descriptor);
    let mut attributes = SecurityAttributes {
        size: size_of::<SecurityAttributes>() as u32,
        descriptor,
        inherit: 0,
    };
    operation(&mut attributes)
}

pub fn owned_pipe(handle: Raw) -> io::Result<bool> {
    let current = user_sid()?;
    let (mut owner, mut descriptor) = (ptr::null_mut(), ptr::null_mut());
    // SAFETY: the caller keeps the pipe open through this synchronous
    // query. The owner SID is borrowed from the returned descriptor.
    unsafe {
        let code = GetSecurityInfo(
            handle,
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION,
            &mut owner,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
            &mut descriptor,
        );
        if code != 0 {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        let _owned = LocalAllocation(descriptor);
        Ok(!owner.is_null() && sid_text(owner)? == current)
    }
}

#[cfg(feature = "full")]
pub fn protect(data: &[u8], encrypt: bool) -> io::Result<Vec<u8>> {
    let input = Blob {
        size: u32::try_from(data.len()).map_err(io::Error::other)?,
        data: data.as_ptr().cast_mut(),
    };
    let mut output = Blob {
        size: 0,
        data: ptr::null_mut(),
    };
    // SAFETY: DPAPI reads the bounded input and supplies the result in
    // a separate allocation. Keep current-user scope and disable prompts.
    let ok = unsafe {
        if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                NO_UI,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                NO_UI,
                &mut output,
            )
        }
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let _owned = LocalAllocation(output.data.cast());
    if output.size == 0 {
        return Ok(Vec::new());
    }
    if output.data.is_null() || output.size as usize > isize::MAX as usize {
        return Err(io::ErrorKind::InvalidData.into());
    }
    // SAFETY: the nonempty result remains allocated through this copy.
    Ok(unsafe { std::slice::from_raw_parts(output.data, output.size as usize) }.to_vec())
}
