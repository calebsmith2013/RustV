// SPDX-License-Identifier: GPL-3.0-only
//! Fixed local performance counters. All selected groups share one native
//! query and one sampling interval. No commands or provider enumeration.
use rustv_std::prelude::TaskFuture;

#[cfg(any(windows, test))]
mod sample;
#[cfg(windows)]
mod windows;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Performance {
    pub p_cpu_percent: Option<f64>,
    pub p_queue_length: Option<f64>,
    pub p_available_mb: Option<f64>,
    pub p_pages_per_second: Option<f64>,
    pub p_reads_per_second: Option<f64>,
    pub p_writes_per_second: Option<f64>,
    pub p_seconds_per_transfer: Option<f64>,
}

/// Sample selected local CPU, memory and disk counters. No reading is
/// returned when the query is unavailable or all groups are disabled.
pub fn performance(cpu: bool, memory: bool, disk: bool) -> TaskFuture<Option<Performance>> {
    #[cfg(windows)]
    if cpu || memory || disk {
        return Box::pin(rustv_std::worker(move || {
            sample::bounded(move || {
                let mut query = windows::Query::open()?;
                sample::read(&mut query, cpu, memory, disk, || {
                    std::thread::sleep(std::time::Duration::from_secs(1))
                })
            })
        }));
    }
    let _ = (cpu, memory, disk);
    Box::pin(async { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_groups_never_starts_a_query() {
        assert_eq!(rustv_std::block_on(performance(false, false, false)), None);
    }

    #[cfg(not(windows))]
    #[test]
    fn other_platforms_do_not_invent_windows_data() {
        assert_eq!(rustv_std::block_on(performance(true, true, true)), None);
    }

    #[cfg(windows)]
    #[test]
    fn a_native_cpu_query_never_populates_unrequested_fields() {
        if let Some(data) = rustv_std::block_on(performance(true, false, false)) {
            assert_eq!(data.p_available_mb, None);
            assert_eq!(data.p_reads_per_second, None);
            assert!(data.p_cpu_percent.is_some() || data.p_queue_length.is_some());
        }
    }
}
