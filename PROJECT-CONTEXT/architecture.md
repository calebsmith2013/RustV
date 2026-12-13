# Architecture

## Compiler

- `bootstrap/compiler.rs` is the Rust driver and seed. The Makefile builds `rustv0`, which translates `compiler/*.rv` to Rust for `rustv1`. Stage one repeats the translation for `rustv2`. The seed must remain buildable before the generated modules exist.
- `compiler/scanner.rv`, `records.rv`, `types.rv` and `expressions.rv` handle scanning, record syntax, types, signatures and binary expressions. See `bootstrap/parser.rs` for statement and primary expression handling. `bootstrap/diagnostics.rs` maps backend locations to RustV.
- Ordinary source files share declarations but keep their imports local. Explicit namespaces begin with `module name;`. `bootstrap/modules.rs` binds file-local imports, checks visibility and preserves source offsets before callback discovery and constant folding. The browser interpreter receives these same tokens. Keep user-facing diagnostics and test case names readable. Exercise both paths with `python3 tests/local_modules.py build/rustv1` and `node tests/local_modules.cjs` after rebuilding the manual.
- The compiler sorts inputs to keep module identities stable. `tools/rust-import/` also handles Cargo migration. Its existing `RustV.toml` workspace settings are described in [native projects](../docs/native-projects.md).

## Libraries and targets

The standard module registry lives in `bootstrap/compiler.rs`. See `stdlib/modules/`, `core/`, `tools/build_std.py` and the Makefile for implementations and generated RustV modules. Check portable support in `bootstrap/targets.rs`. Preserve the pinned dependency mirror when changing Cargo dependencies.

The browser compiler uses the shared frontend compiled to WebAssembly. The interpreter in `playground/` executes the resulting tokens. A native type check alone cannot verify browser execution. `tools/build_docs.py` assembles `build/site/` and the offline ZIP from the manual, examples, frontend and runtime.

### SQLite packages

Use [sqlite](../stdlib/packages/sqlite/lib.rs) for a bounded read snapshot.
[sqlite_store](../stdlib/packages/sqlite_store/lib.rs) handles creation and
immediate write transactions in a separate package. It reuses the same
bundled engine and scalar formats, checks both file header values under
the writer lock and returns a receipt only after commit. The application
supplies trusted SQL and a private directory. Keep untrusted input in
parameters. See the [guide](../docs/api/sqlite_store.md) for the limits.

Build a portable kit with `--package sqlite --package sqlite_store`.
Run `python3 tests/sqlite_store.py build/rustv0 build/rustv1` and
`python3 tests/sqlite_snapshot.py build/rustv0 build/rustv1` with the
two installed drivers. The store suite independently reads the committed
files and checks rollback, row counts, concurrency and file preservation.
The manual example linked for x86-64 and ARM64 Linux and macOS and
x86-64 Windows GNU using precompiled packages. Only Intel macOS ran
it locally. Release-kit qualification runs on each native host.

## Lantern

`core/lantern*.rv` and the portable SDK provide Lantern core. `web --playground` embeds the offline browser interpreter. The separate compiled web and native window backends use LanternEngine. See [the engine guide](../docs/lantern.md), `native/` and `tools/build_lantern.py`.

The pinned engine manifest at the 0.0.2 baseline does not declare GPL-3.0-only. RustV packaging checks the selected revision in `tools/lantern_package.py`. Keep local engine testing separate from public distribution until the selected revision declares the intended license. Changes to the engine itself are handled upstream.
