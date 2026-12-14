// SPDX-License-Identifier: GPL-3.0-only
use super::{Memory, Ticks};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetActiveProcessorCount, GetSystemTimes, ALL_PROCESSOR_GROUPS},
    },
};

pub fn memory() -> Option<Memory> {
    let mut values = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the record has the required length and is writable for the call.
    if unsafe { GlobalMemoryStatusEx(&mut values) } == 0 {
        return None;
    }
    // The page-file fields describe commit limits, not a physical swap size.
    Memory::checked(values.ullTotalPhys, values.ullAvailPhys, None, None)
}

fn ticks(value: FILETIME) -> u64 {
    u64::from(value.dwHighDateTime) << 32 | u64::from(value.dwLowDateTime)
}

pub fn cpu() -> Option<Ticks> {
    // GetSystemTimes is group-local on machines with more than 64 processors.
    if logical_processors()? > 64 {
        return None;
    }
    let (mut idle, mut kernel, mut user) = (
        FILETIME::default(),
        FILETIME::default(),
        FILETIME::default(),
    );
    // SAFETY: the three distinct initialized records are writable for the call.
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } == 0 {
        return None;
    }
    // Kernel time already contains idle time.
    let total = ticks(kernel).checked_add(ticks(user))?;
    let idle = ticks(idle);
    (idle <= total).then_some(Ticks {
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
    // SAFETY: ALL_PROCESSOR_GROUPS is the documented whole-machine selector.
    let n = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
    (n != 0).then_some(u64::from(n))
}

pub(super) fn processor_details(_: Option<u64>) -> (Option<String>, Option<u64>) {
    (brand(), physical_cores())
}

fn physical_cores() -> Option<u64> {
    use std::{
        mem::{align_of, offset_of, size_of},
        ptr,
    };
    use windows_sys::Win32::System::SystemInformation::{
        GetLogicalProcessorInformationEx, RelationProcessorCore, PROCESSOR_RELATIONSHIP,
        SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX as Record,
    };

    let mut size = 0;
    // SAFETY: a null buffer and zero capacity request the required byte size.
    unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, ptr::null_mut(), &mut size) };
    if size == 0 || size > 16 * 1024 * 1024 {
        return None;
    }
    let capacity = size as usize;
    // Initialize every byte including any padding in the union. Walk by
    // the reported Size field as individual records can vary in length.
    const { assert!(align_of::<Record>() <= align_of::<u64>()) }
    let mut records = vec![0u64; capacity.div_ceil(size_of::<u64>())];
    // SAFETY: storage is aligned and has at least the requested byte size.
    // If the topology changes between calls, a short buffer is not a sample.
    if unsafe {
        GetLogicalProcessorInformationEx(
            RelationProcessorCore,
            records.as_mut_ptr().cast(),
            &mut size,
        )
    } == 0
        || size as usize > capacity
    {
        return None;
    }
    // SAFETY: the initialized buffer still owns at least size bytes.
    let data = unsafe { std::slice::from_raw_parts(records.as_ptr().cast::<u8>(), size as usize) };
    let minimum = offset_of!(Record, Anonymous) + size_of::<PROCESSOR_RELATIONSHIP>();
    super::count_core_records(data, RelationProcessorCore, minimum)
}

#[cfg(target_arch = "x86_64")]
fn brand() -> Option<String> {
    use std::arch::x86_64::__cpuid;
    // The three extended leaves hold the human-readable 48-byte brand.
    if __cpuid(0x8000_0000).eax < 0x8000_0004 {
        return None;
    }
    let mut raw = Vec::with_capacity(48);
    for leaf in 0x8000_0002..=0x8000_0004 {
        let words = __cpuid(leaf);
        for value in [words.eax, words.ebx, words.ecx, words.edx] {
            raw.extend_from_slice(&value.to_le_bytes());
        }
    }
    let text = std::str::from_utf8(raw.split(|&b| b == 0).next()?)
        .ok()?
        .trim();
    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(not(target_arch = "x86_64"))]
fn brand() -> Option<String> {
    None
}
