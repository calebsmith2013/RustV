# Native programs and import fixtures

[`native_host.rv`](native_host.rv) builds a standalone file, a directory and
a test executable with every supplied compiler. It verifies a mixed
project, then checks the failed module and summary after an edit. Failed
builds must leave existing sources and executables intact. Run
`build/rustv1 run tests/programs/interop/native_host.rv -- build/rustv0 build/rustv1 build/rustv2`.

[Native imports](native_imports.rv) compare buffer-only output across all
three compilers and check that fields and record parameters still include
their RustV implementations. Run `make check-native-imports`.

The [adapter builder tests](native_builder.rv) exercise literals, macro
boundaries, declarations, calls and invalid input. [Directory tests](native_tree.rv)
check verification order, publication and name collisions. Run both with `make check-native-builder`.
The optional [projection comparison](native_projection.rv) runs against
the full importer with `make compare-native-builder`.

The native import drivers translate the following Rust inputs. They exercise byte storage, paths, records and sets.

- [`rust_import_bytes.rs`](rust_import_bytes.rs)
- [`rust_import_paths.rs`](rust_import_paths.rs)
- [`rust_import_records.rs`](rust_import_records.rs)
- [`rust_import_sets.rs`](rust_import_sets.rs)

[Program index](../README.md) · [Test drivers](../../README.md)
