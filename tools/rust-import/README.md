# Native import helper

[The translator](src/README.md) imports Rust functions and projects,
lowers native RustV and reads workspace manifests. A normal SDK includes
the executable alongside the matching compiler.

[build.rv](build.rv) lists the native modules to translate.
[entry.rv](entry.rv) includes the generated crate root. Cargo uses
[bootstrap copies](../../bootstrap/importer/README.md) for the first build.
The build script runs the same [RustV adapter builder](../native/README.md)
as the SDK. The [manifest](Cargo.toml) keeps the Rust syntax dependencies
for the installed importer, which also accepts external Rust sources.
[schema.rv](schema.rv) and the [compiler](../../compiler/project_manifest.rv)
read application, workspace, library and multi-program manifests with the
[RustV TOML reader](../../core/toml/toml_document.rv).

From the repository root, build and check the helper offline.

```sh
make check-import-seed
RUSTV_CORE_DIR="$PWD/build" cargo test --locked --offline --config build/vendor.toml \
    --manifest-path tools/rust-import/Cargo.toml --target-dir build/import-tests
```

The tests ask the new translator to reproduce the generated modules from
the same RustV inputs. Run `make check-interop` for the installed commands
and [language boundary tests](../../tests/interop/README.md).
