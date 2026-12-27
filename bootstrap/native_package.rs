// SPDX-License-Identifier: GPL-3.0-only
// Cargo needs the root before the RustV importer can generate package code.
// Prefix package outputs to distinguish them from kernels such as zip_writer.
include!(concat!(env!("RUSTV_CORE_DIR"), "/pkg_", env!("CARGO_PKG_NAME"), ".rs"));
