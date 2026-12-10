// SPDX-License-Identifier: GPL-3.0-only
use std::path::PathBuf;
pub type LocalStream = ();
pub type LocalListener = ();
const MESSAGE: &str = "Unix-domain sockets are unavailable";
pub async fn rv_local_bind(_: PathBuf) -> Result<Option<LocalListener>, String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_accept(_: LocalListener, _: u64) -> Result<Option<LocalStream>, String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_connect(_: PathBuf, _: u64) -> Result<Option<LocalStream>, String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_timeout(_: LocalStream, _: u64) {}
pub async fn rv_local_write_line(_: LocalStream, _: String) -> Result<(), String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_read_line(_: LocalStream, _: u64) -> Result<Option<String>, String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_exchange_line(_: LocalStream, _: String) -> Result<String, String> {
    Err(MESSAGE.into())
}
pub async fn rv_local_forward_stdin(_: LocalStream) -> Result<(), String> {
    Err(MESSAGE.into())
}
