// SPDX-License-Identifier: GPL-3.0-only
use super::{rustv, Memory, Ticks};
use std::{ffi::c_void, mem::size_of, ptr};

// Verify the fields used below with tests/programs/packages/host_windows.c.
const ALL_PROCESSOR_GROUPS: u16 = 0xffff;
const PROCESSOR_CORE: i32 = 0;

#[repr(C, align(8))]
#[derive(Default)]
struct MemoryStatus {
    length: u32,
    load: u32,
    total: u64,
    available: u64,
    remaining: [u64; 5],
}

#[repr(C)]
#[derive(Default)]
struct FileTime {
    low: u32,
    high: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalMemoryStatusEx(values: *mut MemoryStatus) -> i32;
    fn GetActiveProcessorCount(group: u16) -> u32;
    fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
    fn GetTickCount64() -> u64;
    fn GetLogicalProcessorInformationEx(relation: i32, data: *mut c_void, size: *mut u32) -> i32;
}

pub fn memory() -> Option<Memory> {
    let mut values = MemoryStatus {
        length: size_of::<MemoryStatus>() as u32,
        ..Default::default()
    };
    // SAFETY: the record has the required length and is writable for the call.
    if unsafe { GlobalMemoryStatusEx(&mut values) } == 0 {
        return None;
    }
    // The page-file fields describe commit limits. Leave physical swap absent.
    Memory::checked(values.total, values.available, None, None)
}

pub fn cpu() -> Option<Ticks> {
    let (total, idle) = rustv::rv__host_windows_cpu(logical_processors(), || {
        let mut idle = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        // SAFETY: three distinct writable FILETIME records live through the call.
        if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
            return None;
        }
        Some((
            idle.low.into(), idle.high.into(),
            kernel.low.into(), kernel.high.into(),
            user.low.into(), user.high.into(),
        ))
    })?;
    Some(Ticks {
        p_total: total,
        p_idle: idle,
        p_iowait: None,
        p_steal: None,
    })
}

pub fn uptime() -> Option<u64> {
    // SAFETY: GetTickCount64 takes no arguments and returns milliseconds.
    Some(unsafe { GetTickCount64() } / 1000)
}

pub fn logical_processors() -> Option<u64> {
    // SAFETY: ALL_PROCESSOR_GROUPS requests the whole-machine count.
    let n = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    (n != 0).then_some(u64::from(n))
}

pub(super) fn processor_details(_: Option<u64>) -> (Option<String>, Option<u64>) {
    (brand(), physical_cores())
}

fn physical_cores() -> Option<u64> {
    let mut size = 0;
    // SAFETY: a null buffer and zero capacity request the required byte size.
    unsafe { GetLogicalProcessorInformationEx(PROCESSOR_CORE, ptr::null_mut(), &mut size) };
    let (words, minimum) =
        rustv::rv__host_windows_buffer(size.into(), size_of::<usize>() as u64)?;
    const { assert!(std::mem::align_of::<u64>() >= 8) }
    let words = usize::try_from(words).ok()?;
    if words < (size as usize).div_ceil(size_of::<u64>()) {
        return None;
    }
    let mut records = vec![0u64; words];
    let capacity = size;
    // SAFETY: the initialized buffer holds at least size writable bytes.
    // Reject a topology change that outgrows the original capacity.
    if unsafe {
        GetLogicalProcessorInformationEx(PROCESSOR_CORE, records.as_mut_ptr().cast(), &mut size)
    } == 0 || size > capacity {
        return None;
    }
    rustv::rv__host_core_records(size.into(), PROCESSOR_CORE as u64, minimum, |i| {
        let i = i as usize;
        records[i / 8].to_ne_bytes()[i % 8].into()
    })
}

#[cfg(target_arch = "x86_64")]
fn brand() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    super::rustv::rv__host_cpuid(|leaf| {
        let words = __cpuid(leaf as u32);
        (words.eax.into(), words.ebx.into(), words.ecx.into(), words.edx.into())
    })
}

#[cfg(not(target_arch = "x86_64"))]
fn brand() -> Option<String> {
    None
}
