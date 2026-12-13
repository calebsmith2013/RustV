// SPDX-License-Identifier: GPL-3.0-only
use super::{Memory, Ticks};

#[cfg(target_os = "linux")]
fn read(name: &'static str, first_line: bool) -> Option<String> {
    use std::{
        fs::OpenOptions,
        io::{BufRead, BufReader, Read},
        os::unix::fs::OpenOptionsExt,
    };
    const MAX: u64 = 65_536;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(name)
        .ok()?;
    if !f.metadata().ok()?.is_file() {
        return None;
    }
    let mut input = BufReader::new(f.take(MAX + 1));
    let mut result = String::new();
    if first_line {
        input.read_line(&mut result).ok()?;
    } else {
        input.read_to_string(&mut result).ok()?;
    }
    (result.len() as u64 <= MAX).then_some(result)
}

fn unsigned(value: &str) -> Option<u64> {
    if !value.as_bytes().iter().all(u8::is_ascii_digit) {
        return None;
    }
    value.parse().ok()
}

fn parse_memory(text: &str) -> Option<Memory> {
    let names = [
        "MemTotal",
        "MemAvailable",
        "MemFree",
        "SwapTotal",
        "SwapFree",
    ];
    let mut values = [None; 5];
    for (key, raw) in text.lines().filter_map(|line| line.split_once(':')) {
        if let Some(i) = names.iter().position(|&name| name == key) {
            let mut tokens = raw.split_whitespace();
            let words = unsigned(tokens.next()?)?;
            if tokens.next()? != "kB" || tokens.next().is_some() || values[i].is_some() {
                return None;
            }
            values[i] = Some(words.checked_mul(1024)?);
        }
    }
    let [total, available, free, swap, remaining] = values;
    Memory::checked(
        total?,
        available.or(free)?,
        swap,
        remaining.or_else(|| swap.filter(|&n| n == 0)),
    )
}

fn parse_cpu(text: &str) -> Option<Ticks> {
    let mut fields = text.split_whitespace();
    if fields.next()? != "cpu" {
        return None;
    }
    // Columns after steal account for guest time already included in user/nice.
    let mut columns = [0u64; 8];
    for item in &mut columns {
        *item = unsigned(fields.next()?)?;
    }
    Some(Ticks {
        p_total: columns.into_iter().try_fold(0u64, u64::checked_add)?,
        p_idle: columns[3].checked_add(columns[4])?,
        p_iowait: Some(columns[4]),
        p_steal: Some(columns[7]),
    })
}

fn parse_seconds(text: &str) -> Option<u64> {
    let token = text.split_whitespace().next()?;
    if let Some((whole, part)) = token.split_once('.') {
        if part.is_empty() || !part.as_bytes().iter().all(u8::is_ascii_digit) {
            return None;
        }
        return unsigned(whole);
    }
    unsigned(token)
}

#[cfg(target_os = "linux")]
pub fn memory() -> Option<Memory> {
    parse_memory(&read("/proc/meminfo", false)?)
}

#[cfg(target_os = "linux")]
pub fn cpu() -> Option<Ticks> {
    parse_cpu(&read("/proc/stat", true)?)
}

#[cfg(target_os = "linux")]
pub fn uptime() -> Option<u64> {
    parse_seconds(&read("/proc/uptime", true)?)
}

#[cfg(target_os = "linux")]
pub fn logical_processors() -> Option<u64> {
    // SAFETY: this constant selects a scalar count, with no pointer arguments.
    u64::try_from(unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) }).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
