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

The import comparisons start from native RustV source. The
[fixture driver](import_source.rv) runs `project lower` and checks the
SHA-256 digest against each original Rust input before creating a temporary
Rust file. A changed projection fails before the compiler comparison.
The [drivers](../../interop/) compare the imported programs with separate
`rustc` builds. Run `make check-interop`.

- [JSON and Parquet byte ranges](rust_import_bytes.rv)
- [Document error classification](rust_import_gitbox.rv)
- [Paths and filenames](rust_import_paths.rv)
- [Named records](rust_import_records.rv)
- [Ordered sets](rust_import_sets.rv)

[Program index](../README.md) · [Test drivers](../../README.md)
