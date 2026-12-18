// SPDX-License-Identifier: GPL-3.0-only
//! Convert independent modules concurrently. Only text crosses worker
//! boundaries. Syntax trees and their proc_macro2 spans stay on one thread.
use std::{
    env,
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

fn budget(value: Option<&str>, modules: usize) -> Result<usize, String> {
    let jobs = match value {
        None => thread::available_parallelism()
            .map_or(1, usize::from)
            .min(4),
        Some(s) => s
            .parse::<usize>()
            .ok()
            .filter(|n| (1..=32).contains(n))
            .ok_or("RUSTV_PROJECT_JOBS must be an integer from 1 to 32")?,
    };
    Ok(jobs.min(modules))
}

pub(super) fn translate<T: Send>(
    modules: usize,
    convert: impl Fn(usize) -> T + Sync,
) -> Result<Vec<T>, String> {
    let setting = env::var_os("RUSTV_PROJECT_JOBS");
    let setting = setting.as_ref().map(|s| s.to_string_lossy());
    let jobs = budget(setting.as_deref(), modules)?;
    if jobs <= 1 {
        return Ok((0..modules).map(convert).collect());
    }

    // Let idle workers pick up more files even if one large module is
    // still being parsed. Reassemble in path order for diagnostics and
    // publication. No worker can publish a partly converted project.
    let next = AtomicUsize::new(0);
    let worker = || {
        let mut done = Vec::new();
        loop {
            let index = next.fetch_add(1, Ordering::Relaxed);
            if index >= modules {
                return done;
            }
            done.push((index, convert(index)));
        }
    };
    thread::scope(|scope| {
        let mut threads = Vec::with_capacity(jobs);
        for _ in 0..jobs {
            // syn's visitor recursively descends nested Rust syntax. Do
            // not depend on the smaller platform default for new threads.
            let handle = thread::Builder::new()
                .stack_size(16 * 1024 * 1024)
                .spawn_scoped(scope, worker)
                .map_err(|err| format!("cannot start a project worker: {err}"))?;
            threads.push(handle);
        }
        let mut rows = Vec::with_capacity(modules);
        for thread in threads {
            rows.extend(thread.join().map_err(|_| "project worker panicked")?);
        }
        rows.sort_unstable_by_key(|(index, _)| *index);
        Ok(rows.into_iter().map(|(_, value)| value).collect())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_worker_count() {
        assert_eq!(budget(Some("1"), 20).unwrap(), 1);
        assert_eq!(budget(Some("32"), 3).unwrap(), 3);
        assert_eq!(budget(Some("32"), 100).unwrap(), 32);
        assert_eq!(budget(None, 0).unwrap(), 0);
        assert!((1..=4).contains(&budget(None, 100).unwrap()));
        for invalid in ["0", "33", "-1", "4x", "1.5", ""] {
            assert!(budget(Some(invalid), 12).is_err());
        }
    }
}
