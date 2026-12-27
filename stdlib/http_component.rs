// SPDX-License-Identifier: GPL-3.0-only
//! Reuse the installed modules, including the kit's task and JSON types.
//! Only applications importing std http link this additional library.
pub use rustv_modules::*;
use rustv_modules::task as task_channels;

#[cfg(test)]
#[forbid(unsafe_code)]
mod socket_pair {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/socket_pair_tests.rs"));
}

mod tls_client {
    include!(concat!(env!("RUSTV_CORE_DIR"), "/tls_client.rs"));
}

#[path = "modules/http.rs"]
pub mod http;
