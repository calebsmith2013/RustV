// SPDX-License-Identifier: GPL-3.0-only
fn main() {
    // The scanner includes runtime sources also compiled by the full SDK.
    println!("cargo:rustc-check-cfg=cfg(feature, values(\"shared-runtime\", \"standalone-runtime\"))");
    for cfg in ["portable_sdk", "rv_scanner", "rv_prebuilt", "bundled_driver", "browser_frontend"] {
        println!("cargo:rustc-check-cfg=cfg({cfg})");
    }
    // Without features this is the independent Rust bootstrap compiler.
    if cfg!(feature = "seed") || cfg!(feature = "stage1") {
        println!("cargo:rustc-cfg=portable_sdk");
    }
    if cfg!(feature = "stage1") {
        println!("cargo:rustc-cfg=rv_scanner");
        println!("cargo:rustc-cfg=rv_prebuilt");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
