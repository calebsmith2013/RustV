// SPDX-License-Identifier: GPL-3.0-only
// The source-tree adapter generator runs before the SDK's file I/O exists.
// Keep the bootstrapping boundary to one input file and one output stream.
#![forbid(unsafe_code)]

use std::io::{self, Write};

#[allow(
    dead_code,
    unused_imports,
    unused_variables,
    unused_parens,
    nonstandard_style
)]
mod builder {
    include!(env!("RUSTV_NATIVE_BUILDER"));
}

fn main() -> io::Result<()> {
    let mut args = std::env::args_os().skip(1);
    let file = args
        .next()
        .filter(|_| args.next().is_none())
        .ok_or_else(|| io::Error::other("usage: rustv-native SOURCE.rv"))?;
    let code = builder::rv_translate(std::fs::read_to_string(&file)?).map_err(|why| {
        io::Error::other(format!("{}: {why}", std::path::Path::new(&file).display()))
    })?;
    io::stdout().lock().write_all(code.as_bytes())
}
