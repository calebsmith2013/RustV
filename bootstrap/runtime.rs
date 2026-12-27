use std::future::Future;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

#[cfg(not(any(feature = "shared-runtime", feature = "standalone-runtime")))]
use std::{
    sync::Mutex,
    task::{Context, Poll, Wake, Waker},
};
#[cfg(not(any(feature = "shared-runtime", feature = "standalone-runtime")))]
include!("seed_executor.rs");
#[cfg(any(feature = "shared-runtime", feature = "standalone-runtime"))]
include!(concat!(env!("RUSTV_CORE_DIR"), "/runtime_executor.rs"));

include!("scalar.rs");
include!("pure.rs");

pub async fn rv_write_bytes(path: String, data: Arc<[u8]>) {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};

    worker(move || {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dest = Path::new(&path);
        let (temporary, mut file) = loop {
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let temporary = dest.with_file_name(format!(".rustv-{}-{id}.tmp", std::process::id()));
            if temporary == dest {
                continue;
            }
            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(&temporary)
            {
                Ok(file) => break (temporary, file),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => panic!("{path}: {e}"),
            }
        };
        let result = file.write_all(&data).and_then(|_| file.flush());
        drop(file);
        if let Err(error) = result.and_then(|_| std::fs::rename(&temporary, dest)) {
            let _ = std::fs::remove_file(temporary);
            panic!("{path}: {error}");
        }
    })
    .await
}

include!("value_types.rs");
#[cfg(feature = "serde-records")]
include!("map_serde.rs");
include!("collections.rs");
include!("sets.rs");
include!("maps.rs");
include!("slices.rs");
include!("sorting.rs");

include!("exit_status.rs");
