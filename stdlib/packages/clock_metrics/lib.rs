// SPDX-License-Identifier: GPL-3.0-only
//! Read the local Linux kernel's clock discipline. The query has no input
//! parameters and cannot set the time or modify synchronization flags.

include!(concat!(env!("RUSTV_CORE_DIR"), "/clock_state.rs"));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Discipline {
    pub p_state: u64,
    pub p_status_flags: u64,
    pub p_synchronized: bool,
}

/// Return the kernel observation, including TIME_ERROR. An unsupported
/// platform, unavailable query or unknown state gives no observation.
pub fn linux_discipline() -> Option<Discipline> {
    #[cfg(all(target_os = "linux", any(target_env = "gnu", target_env = "musl")))]
    {
        use std::mem::{size_of, MaybeUninit};
        use std::os::raw::c_long;

        // Keep the whole record writable and aligned for either Linux ABI.
        // Only read the status word, never any padding copied by the kernel.
        #[repr(C, align(8))]
        struct Query([MaybeUninit<i32>; 64]);
        extern "C" {
            fn adjtimex(query: *mut Query) -> i32;
        }

        // The native GNU time64 ABIs use 64-bit adjustments even on x32.
        // musl uses C long for adjustments independently of time_t.
        let width = if cfg!(all(target_env = "gnu", any(
            target_arch = "x86_64", target_arch = "aarch64", target_arch = "riscv32"
        ))) { 8 } else { size_of::<c_long>() };
        let word = rustv::rv__clock_status_word(width as u64)? as usize;
        let mut query = Query([MaybeUninit::new(0); 64]);
        // SAFETY: all mode bits are clear. The read-only query borrows
        // this 256-byte buffer for one call. See clock_layout.c for size,
        // alignment, field offsets and status constants on target headers.
        let state = unsafe { adjtimex(&mut query) };
        if state < 0 { return None; }
        // SAFETY: the status is an initialized int on a successful query.
        interpret(state, unsafe { query.0[word].assume_init() })
    }
    #[cfg(not(all(target_os = "linux", any(target_env = "gnu", target_env = "musl"))))]
    {
        None
    }
}

#[cfg(any(
    test,
    all(target_os = "linux", any(target_env = "gnu", target_env = "musl"))
))]
fn interpret(state: i32, status: i32) -> Option<Discipline> {
    let state = u64::from(state as u32);
    let status = u64::from(status as u32);
    Some(Discipline {
        p_state: state,
        p_status_flags: status,
        p_synchronized: rustv::rv__clock_synchronized(state, status)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clock_fault_is_evidence_but_syscall_failure_is_absent() {
        assert_eq!(interpret(-1, 0), None);
        assert_eq!(interpret(6, 0), None);
        assert_eq!(interpret(i32::MAX, 0), None);
        let fault = interpret(5, 0).unwrap();
        assert_eq!(fault.p_state, 5);
        assert!(!fault.p_synchronized);
    }

    #[test]
    fn leap_states_and_unrelated_flags_remain_independent() {
        for state in 0..=5 {
            for status in [0, 0x8, 0x40, 0x41, 0x100, i32::MIN, -1] {
                let sample = interpret(state, status).unwrap();
                assert_eq!(sample.p_state, state as u64);
                assert_eq!(sample.p_status_flags, u64::from(status as u32));
                assert_eq!(sample.p_synchronized, state != 5 && status & 0x40 == 0);
            }
        }
    }

    #[cfg(not(target_os = "linux"))]
    #[test]
    fn other_platforms_have_no_linux_clock_evidence() {
        assert_eq!(linux_discipline(), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn native_sample_is_consistent_when_available() {
        if let Some(sample) = linux_discipline() {
            assert_eq!(
                interpret(sample.p_state as i32, sample.p_status_flags as i32),
                Some(sample)
            );
        }
    }
}
