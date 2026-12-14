// SPDX-License-Identifier: GPL-3.0-only
use super::{Memory, Ticks};
use std::{
    ffi::CStr,
    mem::{size_of, zeroed},
    ptr,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

// mach/mach_init.h. libc deprecated this binding and mach2 0.4 does not
// export it. Use the system symbol with the native mach_port_t type.
unsafe extern "C" {
    fn mach_host_self() -> libc::mach_port_t;
}

// Retain a single send right for the process, independent of sample count.
fn host() -> libc::mach_port_t {
    static PORT: OnceLock<libc::mach_port_t> = OnceLock::new();
    // SAFETY: no pointer arguments. The host port is shared within this process.
    *PORT.get_or_init(|| unsafe { mach_host_self() })
}

// SAFETY: callers must select a plain integer or C record with no invalid
// bit patterns and a kernel entry of precisely that type.
unsafe fn scalar<T>(name: &CStr) -> Option<T> {
    let mut out: T = unsafe { zeroed() };
    let mut size = size_of::<T>();
    // SAFETY: name is NUL-terminated. Output points to size writable bytes,
    // and passing a null new-value pointer requests a read only.
    let rc = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&mut out as *mut T).cast(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    (rc == 0 && size == size_of::<T>()).then_some(out)
}

pub fn memory() -> Option<Memory> {
    // SAFETY: hw.memsize is a 64-bit integer. The statistics flavor, output
    // type and count are tied by the Mach API, which measures in integers.
    let total = unsafe { scalar::<u64>(c"hw.memsize") }?;
    let mut pages: libc::vm_statistics64 = unsafe { zeroed() };
    let mut count = libc::HOST_VM_INFO64_COUNT;
    let result = unsafe {
        libc::host_statistics64(
            host(),
            libc::HOST_VM_INFO64,
            ptr::addr_of_mut!(pages).cast(),
            &mut count,
        )
    };
    if result != libc::KERN_SUCCESS || count == 0 {
        return None;
    }
    // Mach's free_count already includes speculative pages. Adding the
    // speculative counter here would count those pages twice.
    let page_size = u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).ok()?;
    if page_size == 0 {
        return None;
    }
    let available = u64::from(pages.free_count).checked_mul(page_size)?;
    // SAFETY: vm.swapusage returns xsw_usage. The kernel reports bytes.
    let swap = unsafe { scalar::<libc::xsw_usage>(c"vm.swapusage") };
    Memory::checked(
        total,
        available,
        swap.as_ref().map(|s| s.xsu_total),
        swap.as_ref().map(|s| s.xsu_avail),
    )
}

pub fn cpu() -> Option<Ticks> {
    // SAFETY: host_cpu_load_info contains only integer counters. The flavor
    // and count match the writable record and the call retains no pointer.
    let mut load: libc::host_cpu_load_info = unsafe { zeroed() };
    let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
    let result = unsafe {
        libc::host_statistics(
            host(),
            libc::HOST_CPU_LOAD_INFO,
            ptr::addr_of_mut!(load).cast(),
            &mut count,
        )
    };
    if result != libc::KERN_SUCCESS || count != libc::HOST_CPU_LOAD_INFO_COUNT {
        return None;
    }
    Some(Ticks {
        p_total: load.cpu_ticks.iter().copied().map(u64::from).sum(),
        p_idle: u64::from(load.cpu_ticks[libc::CPU_STATE_IDLE as usize]),
        p_iowait: None,
        p_steal: None,
    })
}

pub fn uptime() -> Option<u64> {
    // SAFETY: the boot-time sysctl returns a timeval record.
    let boot = unsafe { scalar::<libc::timeval>(c"kern.boottime") }?;
    let now = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs();
    now.checked_sub(u64::try_from(boot.tv_sec).ok()?)
}

pub fn logical_processors() -> Option<u64> {
    // SAFETY: hw.logicalcpu returns a signed 32-bit integer.
    let count = unsafe { scalar::<i32>(c"hw.logicalcpu") }?;
    u64::try_from(count).ok()
}

pub(super) fn processor_details(_: Option<u64>) -> (Option<String>, Option<u64>) {
    // SAFETY: hw.physicalcpu returns the active core count as a signed int.
    let cores = unsafe { scalar::<i32>(c"hw.physicalcpu") }.and_then(|n| u64::try_from(n).ok());
    (brand(), cores)
}

fn brand() -> Option<String> {
    let mut label = [0u8; 512];
    let mut size = label.len();
    // SAFETY: the NUL-terminated name selects a read-only sysctl. The
    // supplied size is the number of writable bytes in label.
    let rc = unsafe {
        libc::sysctlbyname(
            c"machdep.cpu.brand_string".as_ptr(),
            label.as_mut_ptr().cast(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if rc != 0 {
        return None;
    }
    let text = CStr::from_bytes_until_nul(label.get(..size)?)
        .ok()?
        .to_str()
        .ok()?
        .trim();
    (!text.is_empty()).then(|| text.to_owned())
}
