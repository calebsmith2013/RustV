// SPDX-License-Identifier: GPL-3.0-only
//! System declarations for private SDK state. Check record sizes and
//! selectors against tests/programs/runtime/private_layout.c.

use std::ffi::c_void;

pub(super) type Raw = *mut c_void;
pub(super) const TOKEN_QUERY: u32 = 8;
pub(super) const TOKEN_USER: i32 = 1;
pub(super) const SE_FILE_OBJECT: i32 = 1;
pub(super) const OWNER_SECURITY_INFORMATION: u32 = 1;
pub(super) const DACL_SECURITY_INFORMATION: u32 = 4;
pub(super) const SDDL_REVISION_1: u32 = 1;
pub(super) const LOCAL_SYSTEM: i32 = 22;
pub(super) const ADMINISTRATORS: i32 = 26;

#[repr(C)]
pub(crate) struct SecurityAttributes {
    pub(super) size: u32,
    pub(super) descriptor: Raw,
    pub(super) inherit: i32,
}

#[repr(C)]
pub(super) struct TokenUser {
    pub(super) sid: Raw,
    attributes: u32,
}

#[repr(C)]
pub(super) struct Acl {
    revision: u8,
    padding: u8,
    size: u16,
    pub(super) count: u16,
    reserved: u16,
}

#[repr(C)]
pub(super) struct Ace {
    pub(super) kind: u8,
    flags: u8,
    pub(super) size: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    pub(super) fn LocalFree(data: Raw) -> Raw;
    pub(super) fn GetCurrentProcess() -> Raw;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    pub(super) fn OpenProcessToken(process: Raw, access: u32, token: *mut Raw) -> i32;
    pub(super) fn GetTokenInformation(
        token: Raw,
        class: i32,
        info: Raw,
        capacity: u32,
        size: *mut u32,
    ) -> i32;
    pub(super) fn ConvertSidToStringSidW(sid: Raw, text: *mut *mut u16) -> i32;
    pub(super) fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        descriptor: *mut Raw,
        size: *mut u32,
    ) -> i32;
    pub(super) fn GetNamedSecurityInfoW(
        name: *const u16,
        kind: i32,
        flags: u32,
        owner: *mut Raw,
        group: *mut Raw,
        dacl: *mut *mut Acl,
        sacl: *mut *mut Acl,
        descriptor: *mut Raw,
    ) -> u32;
    pub(super) fn GetSecurityInfo(
        handle: Raw,
        kind: i32,
        flags: u32,
        owner: *mut Raw,
        group: *mut Raw,
        dacl: *mut *mut Acl,
        sacl: *mut *mut Acl,
        descriptor: *mut Raw,
    ) -> u32;
    pub(super) fn GetAce(acl: *const Acl, index: u32, ace: *mut Raw) -> i32;
    pub(super) fn EqualSid(left: Raw, right: Raw) -> i32;
    pub(super) fn IsValidSid(sid: Raw) -> i32;
    pub(super) fn IsWellKnownSid(sid: Raw, kind: i32) -> i32;
}

#[cfg(feature = "full")]
pub(super) const NO_UI: u32 = 1;

#[cfg(feature = "full")]
#[repr(C)]
pub(super) struct Blob {
    pub(super) size: u32,
    pub(super) data: *mut u8,
}

#[cfg(feature = "full")]
#[link(name = "crypt32")]
unsafe extern "system" {
    pub(super) fn CryptProtectData(
        input: *const Blob,
        description: *const u16,
        entropy: *const Blob,
        reserved: Raw,
        prompt: Raw,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
    pub(super) fn CryptUnprotectData(
        input: *const Blob,
        description: *mut *mut u16,
        entropy: *const Blob,
        reserved: Raw,
        prompt: Raw,
        flags: u32,
        output: *mut Blob,
    ) -> i32;
}
