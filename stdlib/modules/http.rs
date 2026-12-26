// SPDX-License-Identifier: GPL-3.0-only
#[path = "http/http_client.rs"]
mod outbound;
pub use outbound::*;
#[cfg(feature = "full")]
mod server {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/http_server.rs"));
}
#[cfg(feature = "full")]
pub use server::*;

mod policy {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/http_policy.rs"));
}

fn byte(value: &str, index: u64) -> u64 {
    value
        .as_bytes()
        .get(index as usize)
        .map_or(256, |&c| u64::from(c))
}
