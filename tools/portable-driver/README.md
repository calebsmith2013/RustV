# Portable driver manifest

[Cargo.toml](Cargo.toml) builds [the bootstrap compiler](../../bootstrap/compiler.rs)
with the portable driver configuration. [build.rs](build.rs) supplies
build-time settings. Use [the portable SDK builder](../build_portable_sdk.py)
to assemble the driver with its translated libraries.

The builder first compiles the Rust bootstrap without default features.
It translates the standard library’s SHA-256 sources for the portable seed
(`rustv0`). The `stage1` driver uses the complete generated digest module.
Neither portable driver needs a Cargo registry dependency.
