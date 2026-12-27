# Native programs and import fixtures

[`native_host.rv`](native_host.rv) builds a standalone file, a directory and
a test executable with every supplied compiler. It checks that failed
builds leave existing sources and executables intact. Run
`build/rustv1 run tests/programs/interop/native_host.rv -- build/rustv0 build/rustv1 build/rustv2`.

The native import drivers translate the following Rust inputs. They exercise byte storage, paths, records and sets.

- [`rust_import_bytes.rs`](rust_import_bytes.rs)
- [`rust_import_paths.rs`](rust_import_paths.rs)
- [`rust_import_records.rs`](rust_import_records.rs)
- [`rust_import_sets.rs`](rust_import_sets.rs)

[Program index](../README.md) · [Test drivers](../../README.md)
