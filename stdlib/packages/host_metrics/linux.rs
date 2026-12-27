// SPDX-License-Identifier: GPL-3.0-only
use super::{rustv, Memory, Ticks};

#[cfg(target_os = "linux")]
fn read(name: &'static str, first_line: bool) -> Option<String> {
    bounded_read(name, first_line, 65_536)
}

#[cfg(target_os = "linux")]
fn bounded_read(name: &str, first_line: bool, maximum: u64) -> Option<String> {
    use std::{
        fs::OpenOptions,
        os::unix::fs::OpenOptionsExt,
    };
    let flags = rustv::rv__unix_sample_flags("linux".into(), std::env::consts::ARCH.into())?;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(i32::try_from(flags).ok()?)
        .open(name)
        .ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    super::metric_text::read(f, maximum, first_line)
}

fn parse_memory(input: impl Into<String>) -> Option<Memory> {
    rustv::rv__host_meminfo(input.into()).map(Memory::from_counters)
}

fn parse_cpu(input: impl Into<String>) -> Option<Ticks> {
    let (total, idle, wait, steal) = rustv::rv__host_cpu(input.into())?;
    Some(Ticks {
        p_total: total,
        p_idle: idle,
        p_iowait: Some(wait),
        p_steal: Some(steal),
    })
}

fn parse_seconds(input: impl Into<String>) -> Option<u64> {
    rustv::rv__host_uptime(input.into())
}

#[cfg(target_os = "linux")]
pub fn memory() -> Option<Memory> {
    parse_memory(read("/proc/meminfo", false)?)
}

#[cfg(target_os = "linux")]
pub fn cpu() -> Option<Ticks> {
    parse_cpu(read("/proc/stat", true)?)
}

#[cfg(target_os = "linux")]
pub fn uptime() -> Option<u64> {
    parse_seconds(read("/proc/uptime", true)?)
}

#[cfg(target_os = "linux")]
pub fn logical_processors() -> Option<u64> {
    let online = read("/sys/devices/system/cpu/online", true);
    rustv::rv__host_linux_cpus(online, |key| {
        let key = i32::try_from(key).ok()?;
        // SAFETY: sysconf takes a scalar selector and retains no pointers.
        u64::try_from(unsafe { super::sysconf(key) }).ok()
    })
}

#[cfg(target_os = "linux")]
pub(super) fn processor_details(online: Option<u64>) -> (Option<String>, Option<u64>) {
    // Unlike /proc/stat, this file has one block per CPU. Keep the read
    // bounded while allowing large hosts with hundreds of processor records.
    bounded_read("/proc/cpuinfo", false, 4 * 1024 * 1024)
        .map(|raw| parse_topology(raw, online))
        .unwrap_or_default()
}

fn parse_topology(raw: impl Into<String>, online: Option<u64>) -> (Option<String>, Option<u64>) {
    rustv::rv__host_topology(raw.into(), online)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn reading_a_counter_rejects_final_symlinks_and_directories() {
        use std::{fs::File, os::fd::AsRawFd};

        // The same procfs file is reachable directly and through a final
        // symlink. A bounded read must only succeed on the direct path.
        let path = "/proc/self/status";
        let file = File::open(path).unwrap();
        let link = format!("/proc/self/fd/{}", file.as_raw_fd());
        assert!(bounded_read(path, true, 65536).is_some());
        assert!(bounded_read(&link, true, 65536).is_none());
        assert!(bounded_read("/proc", false, 65536).is_none());
    }

    #[test]
    fn topology_counts_pairs_and_rejects_incomplete_or_repeated_ids() {
        let first = "processor : 0\nmodel name : Example\nphysical id : 0\ncore id : 3\n";
        let sibling = "processor : 1\nphysical id : 0\ncore id : 3\n";
        let other = "processor : 2\nphysical id : 1\ncore id : 3";
        let raw = format!("{first}\n{sibling}\n{other}");
        assert_eq!(
            parse_topology(&raw, Some(3)),
            (Some("Example".into()), Some(2))
        );
        assert_eq!(parse_topology(&raw, Some(4)).1, None);
        assert_eq!(parse_topology(&raw, None).1, None);
        for bad in [
            first,
            "processor: 1",
            "processor: 1\ncore id: 0",
            "processor: 1\ncore id: 0\nphysical id: -1",
            "processor: 1\ncore id: 0\nphysical id: 0\nphysical id: 1",
        ] {
            let raw = format!("{first}\n{bad}");
            assert_eq!(
                parse_topology(&raw, Some(2)),
                (Some("Example".into()), None)
            );
        }
        assert_eq!(parse_topology("processor: 0\n", Some(1)), (None, None));
    }

    #[test]
    fn available_zero_is_observed() {
        let text = "Other: abc\nMemFree: 5 kB\nMemTotal: 16 kB\nSwapTotal: 0 kB\n";
        let m = parse_memory(text).unwrap();
        assert_eq!(
            (m.p_total, m.p_available, m.p_swap_available),
            (16384, 5120, Some(0))
        );
        assert_eq!(
            parse_memory(&format!("{text}MemAvailable: 0 kB"))
                .unwrap()
                .p_available,
            0
        );
        for bad in [
            "MemFree: 5 kB",
            "MemAvailable: 18 kB",
            "SwapFree: 5 MB",
            "MemAvailable: +1 kB",
            "MemAvailable: 1 kB ?",
            "SwapFree: 18014398509481984 kB",
        ] {
            assert!(parse_memory(&format!("{text}{bad}")).is_none(), "{bad}");
        }
    }

    #[test]
    fn aggregate_ticks_only() {
        let t = parse_cpu("cpu 1 2 3 4 5 6 7 8 100 200").unwrap();
        assert_eq!(
            (t.p_total, t.p_idle, t.p_iowait, t.p_steal),
            (36, 9, Some(5), Some(8))
        );
        for bad in [
            "cpu0 1 2 3 4 5 6 7 8",
            "cpu 0 1 2",
            "cpu 0 1 ? 2 3 4 5 6 7",
            "cpu 18446744073709551615 1 0 0 0 0 0 0",
        ] {
            assert!(parse_cpu(bad).is_none());
        }
    }

    #[test]
    fn truncate_seconds_without_rounding() {
        assert_eq!(parse_seconds("23.999 1.25"), Some(23));
        assert_eq!(parse_seconds("0"), Some(0));
        for bad in ["", "1.2.3", "NaN", "-100", "3."] {
            assert!(parse_seconds(bad).is_none());
        }
    }
}
