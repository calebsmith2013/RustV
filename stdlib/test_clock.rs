// SPDX-License-Identifier: GPL-3.0-only
//! One paused runtime per test process. Record logical events, never payloads.
//! A replay drives explicit advances from the trace and checks every checkpoint.
use std::cell::RefCell;
use std::collections::VecDeque;
use std::fs::{self, File};
use std::future::Future;
use std::io::Write;
use std::process::ExitCode;
use tokio::time::{Duration, Instant};

#[allow(unused, nonstandard_style)]
mod session {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/clock_session.rs"));
}

struct Clock {
    start: Instant,
    replay: Option<VecDeque<String>>,
    record: Option<File>,
    progress: session::rv__ClockRun,
}

thread_local! {
    static CLOCK: RefCell<Option<Clock>> = const { RefCell::new(None) };
}

// RustV validates a request before reaching the clock. Hand it the next
// replay row and the exact file position in one thread-local borrow. Do
// not allocate a trace line for ordinary unrecorded channel selections.
#[doc(hidden)]
pub fn checkpoint(
    plan: impl FnOnce(String, u64, Option<String>, Option<u64>) -> Result<(String, u64), String>,
) -> Result<Option<u64>, String> {
    CLOCK.with_borrow_mut(|slot| {
        let Some(clock) = slot.as_mut() else { return Ok(None) };
        let mut request = Some(plan);
        let (progress, step) = session::rv__clock_checkpoint(
            clock.progress.clone(),
            |index, written| {
                let expected = clock.replay.as_mut().map(|rows| rows.pop_front().unwrap_or_default());
                let elapsed = clock.start.elapsed().as_millis().to_string();
                request.take().expect("one clock request")(elapsed, index, expected, written)
            },
            |line| {
                let file = clock.record.as_mut().expect("recording enabled");
                writeln!(file, "{line}").map_err(|e| e.to_string())?;
                Ok(line.len() as u64 + 1)
            },
        );
        clock.progress = progress;
        step.map(Some)
    })
}

// Check range against the active scheduler and drop all clock borrows
// before allowing other tasks to run at the new instant.
#[doc(hidden)]
pub async fn advance_with(
    plan: impl FnOnce(&mut dyn FnMut(u64) -> bool) -> Result<(), String>,
) -> Result<(), String> {
    let mut duration = Duration::ZERO;
    plan(&mut |milliseconds| {
        duration = Duration::from_millis(milliseconds);
        Instant::now().checked_add(duration).is_some()
    })?;
    tokio::time::advance(duration).await;
    Ok(())
}

pub fn run(main: std::pin::Pin<Box<dyn Future<Output = ExitCode>>>) -> ExitCode {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .expect("create virtual test runtime");
    runtime.block_on(async {
        let replay = std::env::var_os("RUSTV_TIME_INPUT").map(|path| {
            fs::read_to_string(path)
                .expect("read time schedule")
                .lines()
                .map(str::to_owned)
                .collect()
        });
        let record = std::env::var_os("RUSTV_TIME_OUTPUT")
            .map(|path| File::create_new(path).expect("create time trace"));
        CLOCK.set(Some(Clock {
            start: Instant::now(),
            progress: session::rv__clock_run(record.is_some()),
            record,
            replay,
        }));
        let result = main.await;
        let state = CLOCK.take().unwrap();
        let remaining = state.replay.is_some_and(|rows| !rows.is_empty());
        match session::rv__clock_finished(state.progress, remaining) {
            Ok(true) => result,
            Ok(false) => ExitCode::FAILURE,
            Err(issue) => {
                eprintln!("{issue}");
                ExitCode::FAILURE
            }
        }
    })
}
