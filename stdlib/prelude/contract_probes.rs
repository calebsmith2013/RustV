// SPDX-License-Identifier: GPL-3.0-only
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::OnceLock;

static ACTIVE: AtomicBool = AtomicBool::new(false);

// Protocol messages must bypass the blocking pool. Otherwise the
// runner can count a worker's wake or retirement as part of a trial.
pub(super) fn observe(text: &str) -> bool {
    if text == "RustV trials done" {
        ACTIVE.store(false, Ordering::SeqCst);
    } else if text
        .strip_prefix("RustV trial ")
        .is_some_and(|s| s.parse::<u64>().is_ok())
    {
        ACTIVE.store(true, Ordering::SeqCst);
    } else {
        return text.starts_with("RustV property ");
    }
    true
}

#[inline]
pub fn active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

// The test driver starts each case without arguments. A copy of that
// program invoked with arguments inherits RUSTV_TEST_CASE, but its stderr
// belongs to the process protocol. Keep probe output out of those pipes.
fn reporting() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var_os("RUSTV_TEST_CASE").is_none() || std::env::args_os().nth(1).is_none()
    })
}

// The first hit in a trial must still count after a hit during setup.
fn first_hit(seen: &AtomicU8) -> Option<u8> {
    if seen.load(Ordering::Relaxed) == 2 {
        return None;
    }
    let phase = if active() { 2 } else { 1 };
    (seen.fetch_max(phase, Ordering::Relaxed) < phase && reporting()).then_some(phase)
}

// The runner merges stdout and stderr. Start every record on a fresh
// line even after a prompt or a write without a trailing newline. A
// hidden first hit cannot be recovered from later calls in this phase.
pub fn site(seen: &AtomicU8, label: &str) {
    if let Some(phase) = first_hit(seen) {
        eprintln!("\nRustV SDK site {phase} {label}");
    }
}

pub fn body(seen: &AtomicU8, label: &str) {
    if first_hit(seen).is_some() {
        eprintln!("\n{label}");
    }
}
