// These entry points hide the backend future types from downstream rustc.
// This keeps Tokio, filesystem and formatting code generation in the SDK.
pub use super::*;
use std::pin::Pin;
pub type TaskFuture<T> = Pin<Box<dyn Future<Output = T> + Send>>;

macro_rules! compiled_calls {
    ($(fn $name:ident($($arg:ident: $ty:ty),*) -> $out:ty;)+) => {$(
        pub fn $name($($arg: $ty),*) -> TaskFuture<$out> {
            Box::pin(super::$name($($arg),*))
        }
    )+};
}

compiled_calls! {
    fn rv_print(text: String) -> ();
    fn rv_sleep(ms: u64) -> ();
    fn rv_args() -> RvList<std::path::PathBuf>;
    fn rv_path_text(path: std::path::PathBuf) -> Result<String, String>;
    fn rv_text_words(text: String) -> RvList<String>;
    fn rv_csv_row(cells: RvList<String>) -> String;
    fn rv_mounts() -> Result<RvList<RvMount>, String>;
    fn rv_space(path: std::path::PathBuf) -> Result<RvSpace, String>;
    fn rv_space_with_timeout(path: std::path::PathBuf, ms: u64) -> Result<RvSpace, String>;
    fn rv_write_bytes(path: String, data: Arc<[u8]>) -> ();
}

// Only the contract SDK shares a phase marker across RustV modules. Each
// test runs in its own process and a trial may hand work to other threads.
#[cfg(feature = "contract-probes")]
#[doc(hidden)]
pub mod contract_probes;

pub fn rv_stderr(text: String) -> TaskFuture<()> {
    #[cfg(feature = "contract-probes")]
    if contract_probes::observe(&text) {
        return Box::pin(async move { eprintln!("{text}") });
    }
    Box::pin(super::rv_stderr(text))
}

pub use super::children::schedule;

// Selected only for standalone programs with one application future.
// No other RustV task can run while this application sleeps or performs
// a blocking operation. Drive it directly on the calling thread.
pub mod serial {
    pub use super::*;

    pub fn run_app(
        main: std::pin::Pin<Box<dyn Future<Output = std::process::ExitCode>>>,
    ) -> std::process::ExitCode {
        crate::serial_driver::drive(main)
    }

    pub async fn rv_print(text: String) {
        println!("{text}");
    }

    pub async fn rv_stderr(text: String) {
        #[cfg(feature = "contract-probes")]
        contract_probes::observe(&text);
        eprintln!("{text}");
    }
}

// Standalone parents use a separate wake loop from their child workers.
pub mod parallel {
    pub use super::*;

    pub fn run_app(
        main: std::pin::Pin<Box<dyn Future<Output = std::process::ExitCode>>>,
    ) -> std::process::ExitCode {
        crate::children::drive(main)
    }
}
