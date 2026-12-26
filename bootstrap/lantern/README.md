# Embedded Lantern sources for the seed compiler

The first compiler can emit synchronous engine callbacks before
`rustv-import` is available. Its two embedded files are generated from the
[canonical RustV sources](../../native/synchronous/README.md). Edit those
sources and regenerate these copies from the repository root.

```sh
make build/rustv-import
for name in engine canvas
do
    build/rustv-import --project lower "native/synchronous/$name.rv" > "build/$name.seed.rs" &&
        cp "build/$name.seed.rs" "bootstrap/lantern/$name.rs" || exit 1
done
make check-engine-seed
```

The SDK build compares both files byte for byte. Keep the RustV source and
its generated copy together in each commit. When changing the lowering
rules, inspect the difference and run `make check-bootstrap` before release.
