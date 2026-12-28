# Native importer seed

Stage zero translates the [RustV native adapter builder](../../tools/native/README.md)
into `build/native_builder.rs`. Cargo compiles that module into the
[build script](build.rs) without external build dependencies. The script
runs on the host even when preparing a cross-target SDK. It lowers the importer's
own [RustV modules](../../tools/rust-import/src/README.md) into Cargo's
target-specific output directory. [The crate root](entry.rs) includes
the resulting entry point. The installed executable runs the translated
modules and has no run-time dependency on the source checkout.

Keep the [parameter and field rules](project_headers.rs) and
[syntax rewriter](project_syntax.rs) as reference translations. The
installed importer checks these against its own parser independently of
the bootstrap builder.

Edit [build.rv](../../tools/rust-import/build.rv),
[entry.rv](../../tools/rust-import/entry.rv),
[project_headers.rv](../../tools/rust-import/src/project_headers.rv)
or [project_syntax.rv](../../tools/rust-import/src/project_syntax.rv)
in the importer. To refresh a changed seed, first build a working
`build/rustv-import` and run the following from the repository root.
Use a temporary output so that a failed translation preserves the seed.

```sh
set -eu
for part in build entry src/project_headers src/project_syntax
do
    name=${part##*/}
    build/rustv-import --project lower "tools/rust-import/$part.rv" > "build/$name.seed"
    cp "build/$name.seed" "bootstrap/importer/$name.rs"
done
make check-import-seed
```

An edit to the native grammar must still let the preceding seed read
the new source. Check the complete translation with
[the importer tests](../../tools/rust-import/README.md).
