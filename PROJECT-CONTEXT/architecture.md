# Architecture

## Compiler

- `bootstrap/compiler.rs` is the Rust driver and seed. The Makefile builds `rustv0`, which translates `compiler/*.rv` to Rust for `rustv1`. Stage one repeats the translation for `rustv2`. The seed must remain buildable before the generated modules exist.
- `compiler/scanner.rv`, `records.rv`, `types.rv` and `expressions.rv` handle scanning, record syntax, types, signatures and binary expressions. See `bootstrap/parser.rs` for statement and primary expression handling. `bootstrap/diagnostics.rs` maps backend locations to RustV.
- Ordinary source files share declarations but keep their imports local. The compiler sorts inputs to keep module identities stable. `tools/rust-import/` also handles Cargo migration. Its existing `RustV.toml` workspace settings are described in [native projects](../docs/native-projects.md).

## Libraries and targets

The standard module registry lives in `bootstrap/compiler.rs`. See `stdlib/modules/`, `core/`, `tools/build_std.py` and the Makefile for implementations and generated RustV modules. Check portable support in `bootstrap/targets.rs`. Preserve the pinned dependency mirror when changing Cargo dependencies.

`tools/extend_portable_sdk.py` builds direct bindings with the target
rlibs already in the kit. Only enable `precompiled-deps` for packages
without a build script or target-specific dependency selection. List
earlier compatible SDK versions explicitly after testing them. The
first binding, `stdlib/packages/gzip`, reuses flate2 from the image
module. On a kit without gzip run
`python3 tests/extend_portable_sdk.py "$SDK"` to check both drivers,
the manifest hashes, an incompatible kit and failed publication.

The browser compiler uses the shared frontend compiled to WebAssembly. The interpreter in `playground/` executes the resulting tokens. A native type check alone cannot verify browser execution. `tools/build_docs.py` assembles `build/site/` and the offline ZIP from the manual, examples, frontend and runtime.

## Lantern

`core/lantern*.rv` and the portable SDK provide Lantern core. `web --playground` embeds the offline browser interpreter. The separate compiled web and native window backends use LanternEngine. See [the engine guide](../docs/lantern.md), `native/` and `tools/build_lantern.py`.

The pinned engine manifest at the 0.0.2 baseline does not declare GPL-3.0-only. RustV packaging checks the selected revision in `tools/lantern_package.py`. Keep local engine testing separate from public distribution until the selected revision declares the intended license. Changes to the engine itself are handled upstream.
