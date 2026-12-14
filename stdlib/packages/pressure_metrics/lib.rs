// SPDX-License-Identifier: GPL-3.0-only
//! Bounded, read-only Linux pressure sources for portable applications.
//! Keep the kernel text so callers can choose windows, units and precision.
//! A process scope and a procfs view are always separate observations.

use rustv_std::prelude::TaskFuture;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(any(target_os = "linux", test))]
mod scope;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pressure {
    pub p_cpu: Option<String>,
    pub p_memory: Option<String>,
    pub p_io: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    pub p_non_root: bool,
    pub p_pressure: Pressure,
    pub p_memory_current: Option<String>,
    pub p_memory_max: Option<String>,
    pub p_cpu_max: Option<String>,
    pub p_cpu_stat: Option<String>,
}

/// Request only the procfs files needed by the caller. In a container
/// these can show stalls across a wider scope than the current group.
pub fn system(cpu: bool, memory: bool, io: bool) -> TaskFuture<Pressure> {
    #[cfg(target_os = "linux")]
    return Box::pin(rustv_std::worker(move || linux::system(cpu, memory, io)));
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (cpu, memory, io);
        Box::pin(async { Pressure::default() })
    }
}

/// Read the caller's verified cgroup v2 files. A move during sampling
/// invalidates the result. Missing controllers remain absent independently.
pub fn current_group() -> TaskFuture<Option<Group>> {
    #[cfg(target_os = "linux")]
    return Box::pin(rustv_std::worker(linux::current_group));
    #[cfg(not(target_os = "linux"))]
    Box::pin(async { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_and_missing_platforms() {
        let empty = rustv_std::block_on(system(false, false, false));
        assert_eq!(empty, Pressure::default());
        let data = rustv_std::block_on(system(false, true, false));
        assert!(data.p_cpu.is_none() && data.p_io.is_none());
        #[cfg(not(target_os = "linux"))]
        {
            assert_eq!(data, Pressure::default());
            assert!(rustv_std::block_on(current_group()).is_none());
        }
    }
}
