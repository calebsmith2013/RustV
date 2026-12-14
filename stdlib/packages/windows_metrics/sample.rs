// SPDX-License-Identifier: GPL-3.0-only
use super::Performance;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

pub(super) trait Counters {
    type Handle;
    fn add(&mut self, path: &str) -> Option<Self::Handle>;
    fn collect(&mut self) -> bool;
    fn formatted(&self, handle: Self::Handle) -> Option<(u32, f64)>;
}

pub(super) fn read<Q: Counters>(
    query: &mut Q,
    cpu: bool,
    memory: bool,
    disk: bool,
    wait: impl FnOnce(),
) -> Option<Performance> {
    let requests = [
        (cpu, r"\Processor(_Total)\% Processor Time"),
        (cpu, r"\System\Processor Queue Length"),
        (memory, r"\Memory\Available MBytes"),
        (memory, r"\Memory\Pages/sec"),
        (disk, r"\PhysicalDisk(_Total)\Disk Reads/sec"),
        (disk, r"\PhysicalDisk(_Total)\Disk Writes/sec"),
        (disk, r"\PhysicalDisk(_Total)\Avg. Disk sec/Transfer"),
    ];
    let handles = requests.map(|(enabled, path)| if enabled { query.add(path) } else { None });
    if handles.iter().all(Option::is_none) || !query.collect() {
        return None;
    }
    wait();
    if !query.collect() {
        return None;
    }
    let values = handles.map(|handle| {
        let (status, value) = query.formatted(handle?)?;
        // PDH_CSTATUS_VALID_DATA and PDH_CSTATUS_NEW_DATA. Checking the
        // call alone can accept a placeholder from an unavailable counter.
        (matches!(status, 0 | 1) && value.is_finite() && value >= 0.0).then_some(value)
    });
    let [cpu, queue, available, pages, reads, writes, latency] = values;
    let result = Performance {
        p_cpu_percent: cpu.filter(|n| *n <= 100.0),
        p_queue_length: queue,
        p_available_mb: available,
        p_pages_per_second: pages,
        p_reads_per_second: reads,
        p_writes_per_second: writes,
        p_seconds_per_transfer: latency,
    };
    (result != Performance::default()).then_some(result)
}

// Some providers can stall inside a native call. Bound the caller's wait
// and keep the slot occupied until that call really returns.
#[cfg(windows)]
pub(super) fn bounded(
    work: impl FnOnce() -> Option<Performance> + Send + 'static,
) -> Option<Performance> {
    static ACTIVE: AtomicBool = AtomicBool::new(false);
    with_slot(&ACTIVE, Duration::from_secs(3), work)
}

fn with_slot(
    active: &'static AtomicBool,
    limit: Duration,
    work: impl FnOnce() -> Option<Performance> + Send + 'static,
) -> Option<Performance> {
    if active.swap(true, Ordering::AcqRel) {
        return None;
    }
    struct Slot(&'static AtomicBool);
    impl Drop for Slot {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let slot = Slot(active);
    let (tx, rx) = mpsc::sync_channel(1);
    thread::Builder::new()
        .spawn(move || {
            let value = work();
            drop(slot);
            let _ = tx.send(value);
        })
        .ok()?;
    rx.recv_timeout(limit).ok()?
}

#[cfg(test)]
mod tests;
