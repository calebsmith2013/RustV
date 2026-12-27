// SPDX-License-Identifier: GPL-3.0-only
// The full and standalone libraries share task types, module visibility
// and implementation. The including library selects its test recorder.
mod task_cache {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_cache.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_cache.rs");
    }
}
#[doc(hidden)]
pub mod task_buffer {
    pub mod error {
        include!(concat!(env!("RUSTV_CORE_DIR"), "/task_error.rs"));
    }
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_buffer.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_buffer.rs"]
mod task_buffer_tests;
#[doc(hidden)]
pub mod task_gate {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_gate.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_gate.rs"]
mod task_gate_tests;
#[doc(hidden)]
pub mod task_worker {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_worker.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_worker.rs"]
mod task_worker_tests;
#[doc(hidden)]
pub mod task_clock {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_clock.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_clock.rs"]
mod task_clock_tests;
mod task_signal {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_signal.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_signal.rs"]
mod task_signal_tests;
mod task_channels {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_channels.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_channels.rs"]
mod task_channel_tests;
#[doc(hidden)]
pub mod task_set {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_set.rs"));
}
#[cfg(test)]
#[path = "tests/unit/task_set.rs"]
mod task_set_tests;
mod task_jobs {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_jobs.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_jobs.rs");
    }
}
mod task_pool {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/task_pool.rs"));
    #[cfg(test)]
    mod tests {
        include!("tests/unit/task_queue.rs");
    }
}
pub mod task {
    pub use super::task_buffer::error;
    pub use super::task_cache::*;
    pub use super::task_channels::*;
    pub use super::task_jobs::*;
    pub use super::task_pool::*;

    mod host {
        pub(super) async fn rv_available_cpus() -> Option<u64> {
            std::thread::available_parallelism().ok().map(|count| count.get() as u64)
        }
    }
    pub(super) mod policy {
        #![allow(unused_braces, unused_parens, nonstandard_style)]
        use super::host;
        use rustv_std::prelude::*;
        include!(concat!(env!("RUSTV_CORE_DIR"), "/task.rs"));
    }
    pub use policy::rv_cpu_count;
    pub(crate) use policy::rv__worker_limit as worker_limit;

    // The inline retry macro is also expanded in client crates.
    #[doc(hidden)]
    pub use super::task_cache::state::{
        rv_retry as retry_plan, rv__Retry as RetryPlan, rv__RetryStep as RetryStep,
    };
    #[doc(hidden)]
    pub use super::task_cache::state::{rv__retry_next as retry_next, rv__retry_start as retry_start};
}
