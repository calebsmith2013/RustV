// SPDX-License-Identifier: GPL-3.0-only
use super::{rustv, Memory, Ticks};
use std::{
    ffi::{c_char, c_void, CStr},
    ptr,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

// Mach reports counts in 32-bit words. Check these declarations against
// both Darwin SDK layouts in tests/programs/packages/host_layout.c.
const HOST_CPU_LOAD_INFO: i32 = 3;
const HOST_VM_INFO64: i32 = 4;
const SC_PAGESIZE: i32 = 29;

#[repr(C, align(8))]
struct VmStats([u32; 38]);

unsafe extern "C" {
    fn mach_host_self() -> u32;
    fn host_statistics(host: u32, flavor: i32, data: *mut i32, count: *mut u32) -> i32;
    fn host_statistics64(host: u32, flavor: i32, data: *mut i32, count: *mut u32) -> i32;
    fn sysctlbyname(
        name: *const c_char,
        data: *mut c_void,
        size: *mut usize,
        new_value: *mut c_void,
        new_size: usize,
    ) -> i32;
}

// Retain a single send right for the process, independent of sample count.
fn host() -> u32 {
    static PORT: OnceLock<u32> = OnceLock::new();
    // SAFETY: no pointer arguments. The host port is shared within this process.
    *PORT.get_or_init(|| unsafe { mach_host_self() })
}

// Read-only sysctl with a bounded buffer. No typed reads of kernel memory.
fn query(name: &CStr, out: &mut [u8]) -> Option<usize> {
    let mut size = out.len();
    // SAFETY: name is NUL-terminated. The output has size writable bytes
    // and the null new-value pointer requests a read only.
    let rc = unsafe {
        sysctlbyname(
            name.as_ptr(),
            out.as_mut_ptr().cast(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    (rc == 0 && size <= out.len()).then_some(size)
}

fn scalar<const N: usize>(name: &CStr) -> Option<[u8; N]> {
    let mut data = [0; N];
    (query(name, &mut data)? == N).then_some(data)
}

pub fn memory() -> Option<Memory> {
    let total = u64::from_ne_bytes(scalar(c"hw.memsize")?);
    let mut pages = VmStats([0; 38]);
    let mut count = pages.0.len() as u32;
    // SAFETY: the flavor selects a vm_statistics64 record. The aligned
    // buffer holds count writable words. Neither pointer is retained.
    let result = unsafe {
        host_statistics64(host(), HOST_VM_INFO64, pages.0.as_mut_ptr().cast(), &mut count)
    };
    let free = rustv::rv__host_mach_free(
        result == 0, count.into(), pages.0.len() as u64,
        |i| u64::from(pages.0[i as usize]),
    )?;
    // SAFETY: this Darwin selector takes no pointer arguments.
    let size = u64::try_from(unsafe { super::sysconf(SC_PAGESIZE) }).ok()?;
    let mut swap = [0; 32];
    let length = query(c"vm.swapusage", &mut swap).unwrap_or(0);
    let (capacity, available) =
        rustv::rv__host_mach_swap(length as u64, |i| u64::from(swap[i as usize]));
    rustv::rv__host_mach_memory(total, free, size, capacity, available).map(Memory::from_counters)
}

pub fn cpu() -> Option<Ticks> {
    let mut ticks = [0u32; 4];
    let mut count = ticks.len() as u32;
    // SAFETY: the flavor selects four CPU state counters. Each occupies
    // one writable word in ticks and the call retains no pointer.
    let result = unsafe {
        host_statistics(host(), HOST_CPU_LOAD_INFO, ticks.as_mut_ptr().cast(), &mut count)
    };
    let (total, idle) =
        rustv::rv__host_mach_cpu(result == 0, count.into(), |i| u64::from(ticks[i as usize]))?;
    Some(Ticks {
        p_total: total,
        p_idle: idle,
        p_iowait: None,
        p_steal: None,
    })
}

pub fn uptime() -> Option<u64> {
    let mut boot = [0; 16];
    let size = query(c"kern.boottime", &mut boot)?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    rustv::rv__host_mach_uptime(now, size as u64, |i| u64::from(boot[i as usize]))
}

fn processors(name: &CStr) -> Option<u64> {
    u64::try_from(i32::from_ne_bytes(scalar(name)?)).ok()
}

pub fn logical_processors() -> Option<u64> {
    processors(c"hw.logicalcpu")
}

pub(super) fn processor_details(_: Option<u64>) -> (Option<String>, Option<u64>) {
    (brand(), processors(c"hw.physicalcpu"))
}

fn brand() -> Option<String> {
    let mut label = [0u8; 512];
    let size = query(c"machdep.cpu.brand_string", &mut label)?;
    rustv::rv__host_brand(label[..size].into(), true)
}
