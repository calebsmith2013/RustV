// SPDX-License-Identifier: GPL-3.0-only
//! Read the local Linux kernel's clock discipline. The query has no input
//! parameters and cannot set the time or modify synchronization flags.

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
        // SAFETY: timex is a C record of integer fields. Initializing the
        // entire structure to zero selects a read-only query (modes = 0).
        // The call only borrows the writable buffer for its duration.
        let mut query: libc::timex = unsafe { std::mem::zeroed() };
        let state = unsafe { libc::adjtimex(&mut query) };
        interpret(state, query.status)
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
    // Check the kernel ABI at compile time and run the same fixtures on
    // non-Linux development machines.
    #[cfg(all(target_os = "linux", any(target_env = "gnu", target_env = "musl")))]
    const _: () = {
        assert!(libc::TIME_OK == 0 && libc::TIME_INS == 1 && libc::TIME_DEL == 2);
        assert!(libc::TIME_OOP == 3 && libc::TIME_WAIT == 4 && libc::TIME_ERROR == 5);
        assert!(libc::STA_UNSYNC == 0x0040);
    };
    if !(0..=5).contains(&state) {
        return None;
    }
    Some(Discipline {
        p_state: state as u64,
        p_status_flags: u64::from(status as u32),
        p_synchronized: state != 5 && status & 0x0040 == 0,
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
