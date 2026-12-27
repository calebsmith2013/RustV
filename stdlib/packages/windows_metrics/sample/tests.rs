// SPDX-License-Identifier: GPL-3.0-only
use super::*;

#[derive(Default)]
struct Fixture {
    paths: Vec<String>,
    failed: Option<usize>,
    calls: usize,
    missing: Option<usize>,
    data: [Option<(u32, f64)>; 7],
}

impl Counters for Fixture {
    fn add(&mut self, path: &str) -> Option<usize> {
        let index = self.paths.len();
        self.paths.push(path.to_owned());
        (Some(index) != self.missing).then_some(index)
    }

    fn collect(&mut self) -> bool {
        self.calls += 1;
        self.failed != Some(self.calls)
    }

    fn formatted(&self, index: usize) -> Option<(u32, f64)> {
        assert_eq!(self.calls, 2);
        self.data[index]
    }
}

#[test]
fn group_selection_and_shared_interval() {
    for mask in 0..8 {
        let mut source = Fixture {
            data: [Some((0, 0.0)); 7],
            ..Default::default()
        };
        let mut waits = 0;
        let (cpu, mem, disk) = (mask & 1 != 0, mask & 2 != 0, mask & 4 != 0);
        let output = read(&mut source, cpu, mem, disk, || waits += 1);
        assert_eq!(source.calls, if mask == 0 { 0 } else { 2 });
        assert_eq!(waits, usize::from(mask != 0));
        assert_eq!(output.is_some(), mask != 0);
        let values = output.unwrap_or_default();
        assert_eq!(values.p_cpu_percent, cpu.then_some(0.0));
        assert_eq!(values.p_queue_length.is_some(), cpu);
        assert_eq!(values.p_pages_per_second.is_some(), mem);
        assert_eq!(values.p_available_mb.is_some(), mem);
        assert_eq!(values.p_reads_per_second.is_some(), disk);
        assert_eq!(values.p_writes_per_second.is_some(), disk);
        assert_eq!(values.p_seconds_per_transfer.is_some(), disk);
        assert_eq!(
            source.paths.len(),
            2 * usize::from(cpu) + 2 * usize::from(mem) + 3 * usize::from(disk)
        );
        assert!(source
            .paths
            .iter()
            .all(|p| p.starts_with('\\') && !p.starts_with("\\\\") && !p.contains('*')));
    }
}

#[test]
fn paths_and_units_match_their_output_fields() {
    let mut source = Fixture {
        data: [23.5, 2.0, 8192.0, 7.0, 101.0, 500.0, 0.02].map(|value| Some((1, value))),
        ..Default::default()
    };
    let result = read(&mut source, true, true, true, || {}).unwrap();
    assert_eq!(
        source.paths,
        [
            r"\Processor(_Total)\% Processor Time",
            r"\System\Processor Queue Length",
            r"\Memory\Available MBytes",
            r"\Memory\Pages/sec",
            r"\PhysicalDisk(_Total)\Disk Reads/sec",
            r"\PhysicalDisk(_Total)\Disk Writes/sec",
            r"\PhysicalDisk(_Total)\Avg. Disk sec/Transfer",
        ]
    );
    assert_eq!(result.p_cpu_percent, Some(23.5));
    assert_eq!(result.p_queue_length, Some(2.0));
    assert_eq!(result.p_available_mb, Some(8192.0));
    assert_eq!(result.p_pages_per_second, Some(7.0));
    assert_eq!(result.p_reads_per_second, Some(101.0));
    assert_eq!(result.p_writes_per_second, Some(500.0));
    assert_eq!(result.p_seconds_per_transfer, Some(0.02));
}

#[test]
fn absent_and_invalid_counters_leave_other_fields_intact() {
    let mut source = Fixture {
        missing: Some(1),
        data: [
            Some((0, 100.1)),
            Some((0, 3.0)),
            Some((1, 4096.0)),
            Some((0x800007d0, 0.0)),
            Some((0, f64::NAN)),
            Some((1, -0.1)),
            Some((0, 0.025)),
        ],
        ..Default::default()
    };
    assert_eq!(
        read(&mut source, true, true, true, || {}),
        Some(Performance {
            p_available_mb: Some(4096.0),
            p_seconds_per_transfer: Some(0.025),
            ..Default::default()
        })
    );
}

#[test]
fn incomplete_intervals_cannot_produce_rate_samples() {
    for failed in [Some(1), Some(2), None] {
        let mut source = Fixture {
            failed,
            ..Default::default()
        };
        if failed.is_some() {
            source.data[0] = Some((0, 80.0));
        }
        let mut waits = 0;
        assert_eq!(read(&mut source, true, false, false, || waits += 1), None);
        assert_eq!(waits, usize::from(failed != Some(1)));
    }
}

#[test]
fn timeout_holds_the_slot_until_the_worker_returns() {
    static BUSY: AtomicBool = AtomicBool::new(false);
    let (tx, rx) = mpsc::channel();
    let (done, finished) = mpsc::channel();
    let result = with_slot(&BUSY, Duration::ZERO, move || {
        rx.recv().unwrap();
        done.send(()).unwrap();
        Some(Performance::default())
    });
    assert_eq!(result, None);
    assert!(BUSY.load(Ordering::Acquire));
    assert_eq!(
        with_slot(&BUSY, Duration::from_secs(1), || panic!("second worker")),
        None
    );
    tx.send(()).unwrap();
    finished.recv_timeout(Duration::from_secs(5)).unwrap();
    let limit = std::time::Instant::now() + Duration::from_secs(5);
    while BUSY.load(Ordering::Acquire) {
        assert!(std::time::Instant::now() < limit);
        thread::yield_now();
    }
    let sample = Performance {
        p_cpu_percent: Some(0.0),
        ..Default::default()
    };
    assert_eq!(
        with_slot(&BUSY, Duration::from_secs(5), move || Some(sample)),
        Some(sample)
    );
    assert!(!BUSY.load(Ordering::Acquire));
}

#[test]
fn limits_apply_only_to_valid_finite_counters() {
    for value in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::MIN_POSITIVE] {
        let mut source = Fixture {
            data: [Some((1, value)); 7],
            ..Default::default()
        };
        assert_eq!(read(&mut source, true, true, true, || {}), None);
    }
    let mut source = Fixture {
        data: [Some((0, f64::MAX)); 7],
        ..Default::default()
    };
    let data = read(&mut source, true, true, true, || {}).unwrap();
    assert_eq!(data.p_cpu_percent, None);
    assert_eq!(data.p_queue_length, Some(f64::MAX));
    assert_eq!(data.p_seconds_per_transfer, Some(f64::MAX));
}
