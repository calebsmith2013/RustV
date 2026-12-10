//! Keep portable applications buildable when the platform backend is unavailable.
use rustv_std::{prelude::TaskFuture, RvList};
use std::path::PathBuf;
fn unavailable<T: Send + 'static>() -> TaskFuture<Result<T, String>> {
    Box::pin(async { Err("this SDK service currently requires Linux".into()) })
}
pub mod service {
    use super::*;
    pub fn rv_install(
        _: String,
        _: String,
        _: RvList<PathBuf>,
        _: u64,
        _: u64,
    ) -> TaskFuture<Result<(), String>> {
        unavailable()
    }
    pub fn rv_start(_: String, _: String) -> TaskFuture<Result<(), String>> {
        unavailable()
    }
    pub fn rv_status(_: String) -> TaskFuture<Result<String, String>> {
        unavailable()
    }
    pub fn rv_remove(_: String) -> TaskFuture<Result<(), String>> {
        unavailable()
    }
    pub fn rv_serve(_: String) -> TaskFuture<Result<(), String>> {
        unavailable()
    }
}
pub mod vault {
    use super::*;
    pub fn rv_set(_: PathBuf, _: String, _: String) -> TaskFuture<Result<(), String>> {
        unavailable()
    }
    pub fn rv_get(_: PathBuf, _: String) -> TaskFuture<Result<Option<String>, String>> {
        unavailable()
    }
    pub fn rv_delete(_: PathBuf, _: String) -> TaskFuture<Result<bool, String>> {
        unavailable()
    }
    pub fn rv_names(_: PathBuf) -> TaskFuture<Result<RvList<String>, String>> {
        unavailable()
    }
}
