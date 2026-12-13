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
