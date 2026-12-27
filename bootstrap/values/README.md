# Synchronous value seeds

The seed compiler can emit a synchronous module with only rustc installed.
It needs nine native fragments before the RustV importer can be built.
The files here are generated copies. Change the RustV originals in
[bytes](../../stdlib/modules/bytes/README.md), [text](../../stdlib/modules/text/README.md)
or [types](../../stdlib/modules/types/README.md).

| Source directory | Fragments |
| --- | --- |
| `stdlib/modules/bytes` | `byte_storage`, `byte_segments`, `byte_pairs` |
| `stdlib/modules/text` | `text_storage`, `text_segments` |
| `stdlib/modules/types` | `iter_types`, `seq_types`, `stats_types`, `text_types` |

Run `make check-value-seeds` from the repository root. It lowers the current
sources into `build/` and checks every copy. To update one projection after a
source change, build and copy just the affected fragment. For example, a
change to `stdlib/modules/text/text_storage.rv` uses these commands.

```sh
make build/text_storage.rs
cp build/text_storage.rs bootstrap/values/text_storage.rs
make check-value-seeds
```

The [synchronous emitter](../synchronous.rs) adjusts paths to the local
prelude where necessary. SDK modules use the freshly lowered bindings.
Both the regular compiler build and the portable SDK check for drift.
