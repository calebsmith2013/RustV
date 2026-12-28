# Compiler bootstrap and driver

[compiler.rs](compiler.rs) builds the seed compiler and provides the
command-line driver shared by later stages. [The RustV compiler](../compiler/README.md)
supplies passes used in those stages. Run `make compiler build/rustv2`
from the repository root to build all three.

The [portable SDK builder](../tools/build_portable_sdk.py) compiles this
same entry point directly for the host. The temporary bootstrap emits
the seed's digest code. The portable seed then translates the RustV
compiler and SDK sources for the installed driver. See
[portable linking](../PROJECT-CONTEXT/portable-linking.md) for the
build order and remaining package dependencies.

[native_builder.rs](native_builder.rs) supplies file I/O to the
[RustV adapter builder](../tools/native/README.md) while the SDK itself
is being built. The bootstrap executable accepts one native source file.

[gitbox.rs](gitbox.rs) is a bootstrap projection of the
[Gitbox consumer generator](../ports/gitbox/compat/seed.rv). Cargo reads
it before the source checkout has a compiler or any generated modules.
`native_library.rs`, `native_package.rs`, `native_test.rs`, `native_host_test.rs`
and `native_api_test.rs` are the separate Cargo target roots. Run
`make check-gitbox-storage-sources` after updating the generator.

The [synchronous value seeds](values/README.md) keep byte, text, iterator,
sequence and statistics support available before the importer exists.

| Change | Start here |
| --- | --- |
| Native project syntax | [Importer seed](importer/README.md) and [RustV importer](../tools/rust-import/src/README.md) |
| Native library entry points | [Cargo include](native_library.rs) loads the generated file named after each package from `RUSTV_CORE_DIR`. The package manifest sets its lint policy. |
| Native integration tests | [Cargo test entry](native_test.rs) loads `<package>_test_<target>.rs` from the same directory. The optional [host test root](native_host_test.rs) uses this entry point under a distinct Cargo target. |
| Built-in functions | [Core API](../docs/api/core.md), [compiler registry](compiler.rs), [generated signatures](standard.api) |
| Native buffer operations | [Intrinsic names](native_intrinsics.api) list the types and functions implemented by both buffer interfaces. The [compiler](../compiler/abi.rv) includes the native kernels for other names. |
| Module availability | [Synchronous imports](synchronous.rs), [target table](capabilities.api), [command SDK exclusions](standalone.api) |
| Native RustV SDK packages | [Shared bootstrap entry point](native_package.rs) and [package sources](../stdlib/packages/README.md) |
| Project groups and local imports | [Workspace support](workspace/README.md) |
| Editor support | [Language server](lsp/README.md) |
| Embedded engine callbacks | [Generated bootstrap copies](lantern/README.md), [RustV sources](../native/synchronous/README.md) |
| New games | [Starter tests](starter_tests/README.md) |

Edit the source declarations and regenerate the tables with
`python3 tools/standard_signatures.py --write`. See [architecture](../PROJECT-CONTEXT/architecture.md)
for the bootstrap boundary and the [verification guide](../PROJECT-CONTEXT/verification.md)
for stage comparisons.
