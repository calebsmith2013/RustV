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
    fn rv_stderr(text: String) -> ();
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

pub fn schedule(child: TaskFuture<()>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(child)
}
