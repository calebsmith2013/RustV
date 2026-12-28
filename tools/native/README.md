# Native RustV adapter builder

This directory translates the SDK's checked-in `use rust native;` modules
before a host runtime or an importer is available. The bootstrap compiler
emits these four ordinary RustV files as one synchronous module. The
[bootstrap entry point](../../bootstrap/native_builder.rs) reads a file and
writes the translated bytes to standard output.

| Source | Responsibility |
| --- | --- |
| [tokens.rv](tokens.rv) | Classify syntax marks, preserve byte positions and balance groups around comments, raw literals and lifetimes |
| [headers.rv](headers.rv) | Lower parameters, named struct and union fields and named enum payloads while preserving comments |
| [calls.rv](calls.rv) | Identify type positions, unqualified variants, methods and explicit raw names |
| [lower.rv](lower.rv) | Check the native marker and combine ordered edits without changing unrelated bytes |

A token carries byte offsets and a small syntax mark. The translator
reads the spelling from the original UTF-8 only when it needs to copy
or replace it. Declarations already in output order keep the first
scan's delimiter links. Moving a name can change how neighboring
characters combine, so changed declarations still get a fresh scan.

[Named variants](../../docs/native-projects.md#native-profile) may
mix type-first fields and existing `name: type` fields. The header pass
and the type pass use the same variant list. A discriminant can contain
a constant expression with local declarations.

The builder handles the source forms used by the pinned modules. The
backend still checks the resulting program. The [project importer](../rust-import/README.md)
provides the complete Rust syntax check, mapped diagnostics and Rust
project conversion in the full SDK.

The [standalone project tool](../native_project.rv) uses the same RustV
code once the command kit exists. It supports single modules and directory
trees, compiles regular RustV helpers with the adjacent compiler and
publishes the output together after every input succeeds.
`project verify DIRECTORY` checks the same modules without publishing any
files. It counts native and synchronous modules and reports translation
failures in source path order. Verification and emission use up to four
workers by default, capped by available CPUs and module count. Set
`RUSTV_PROJECT_JOBS` to a number from 1 to 32 to override the CPU limit.
Use the native build to check linkage.

## Reproduce the checks

```sh
make check-native-builder
make check-lantern-standalone
make compare-native-builder
```

The first command compares all three compiler stages and exercises
[syntax and errors](../../tests/programs/interop/native_builder.rv) and
[tree publication](../../tests/programs/interop/native_tree.rv).
The second builds the pinned engine and RustV-SDL with the standalone kit.
The last is an independent comparison against the full project importer.
It requires Git, the full build toolchain and both submodule checkouts.
Run it before adding a new native spelling or changing a submodule pin.
