// SPDX-License-Identifier: GPL-3.0-only
//! Aggregate local capacity and CPU time. No process list or child commands.
//! Each reading is independent and unsupported readings remain absent.

#[cfg(any(target_os = "linux", test))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub p_total: u64,
    pub p_available: u64,
    pub p_swap_total: Option<u64>,
    pub p_swap_available: Option<u64>,
}

impl Memory {
    fn checked(
        total: u64,
        available: u64,
        capacity: Option<u64>,
        free: Option<u64>,
    ) -> Option<Self> {
        if total == 0 || available > total {
            return None;
        }
        Some(Self {
            p_total: total,
            p_available: available,
            p_swap_total: capacity,
            p_swap_available: free.filter(|n| capacity.is_some_and(|max| *n <= max)),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticks {
    pub p_total: u64,
    pub p_idle: u64,
    pub p_iowait: Option<u64>,
    pub p_steal: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Load {
    pub p_one: f64,
    pub p_five: f64,
    pub p_fifteen: f64,
}

/// Take two samples around the application's own delay to compute utilization.
pub fn cpu() -> Option<Ticks> {
    platform::cpu()
}

pub fn memory() -> Option<Memory> {
    platform::memory()
}

pub fn uptime() -> Option<u64> {
    platform::uptime()
}

/// Number of logical processors online, independent of process quotas.
pub fn logical_processors() -> Option<u64> {
    platform::logical_processors().filter(|n| *n > 0)
}

/// Effective parallelism available to the calling process.
pub fn parallelism() -> Option<u64> {
    std::thread::available_parallelism()
        .ok()
        .map(|v| v.get() as u64)
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn load() -> Option<Load> {
    let mut loads = [0.0; 3];
    // SAFETY: getloadavg receives a writable array of exactly three doubles.
    let count = unsafe { libc::getloadavg(loads.as_mut_ptr(), 3) };
    if count != 3 || !loads.iter().all(|x| x.is_finite() && *x >= 0.0) {
        return None;
    }
    Some(Load {
        p_one: loads[0],
        p_five: loads[1],
        p_fifteen: loads[2],
    })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn load() -> Option<Load> {
    None
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod platform {
    pub fn memory() -> Option<super::Memory> {
        None
    }
    pub fn cpu() -> Option<super::Ticks> {
        None
    }
    pub fn uptime() -> Option<u64> {
        None
    }
    pub fn logical_processors() -> Option<u64> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_and_swap_counts_are_independent() {
        assert_eq!(Memory::checked(0, 0, None, None), None);
        assert_eq!(Memory::checked(1, 2, None, None), None);
        assert_eq!(
            Memory::checked(5, 0, Some(2), Some(3))
                .unwrap()
                .p_swap_available,
            None
        );
        assert_eq!(
            Memory::checked(5, 0, None, Some(1))
                .unwrap()
                .p_swap_available,
            None
        );
        assert_eq!(
            Memory::checked(5, 0, Some(0), Some(0))
                .unwrap()
                .p_swap_available,
            Some(0)
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    fn local_readings_have_consistent_units() {
        let m = memory().expect("physical memory");
        assert!(m.p_available <= m.p_total && m.p_total > 0);
        let t = cpu().expect("CPU counters");
        assert!(t.p_idle <= t.p_total);
        assert!(uptime().is_some());
        assert!(logical_processors().is_some_and(|n| n > 0));
        assert!(parallelism().is_some_and(|n| n > 0));
    }
}
