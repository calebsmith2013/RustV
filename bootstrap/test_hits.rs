// SPDX-License-Identifier: GPL-3.0-only
// Included only in native test executables compiled for coverage.
static __RUSTV_HITS: [std::sync::atomic::AtomicBool; __RUSTV_PROBES] =
    [const { std::sync::atomic::AtomicBool::new(false) }; __RUSTV_PROBES];

fn __rustv_hit(id: usize) {
    __RUSTV_HITS[id].store(true, std::sync::atomic::Ordering::Relaxed);
}

struct __RustvHits(std::path::PathBuf);

impl Drop for __RustvHits {
    fn drop(&mut self) {
        let flags: Vec<u8> = __RUSTV_HITS
            .iter()
            .map(|hit| u8::from(hit.load(std::sync::atomic::Ordering::Relaxed)))
            .collect();
        if let Err(e) = std::fs::write(&self.0, flags) {
            eprintln!("cannot write test coverage data: {e}");
        }
    }
}
