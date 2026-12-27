# Synchronous value seeds

The seed compiler can emit a synchronous module with only rustc installed.
The compiler and importer use twelve generated fragments before the
importer can regenerate them from RustV. The native importer uses the
SHA-256 stream for archive checks. The synchronous compiler needs error
storage and the scalar bounds handler alongside its type and byte helpers.
Edit the RustV sources under [stdlib/modules](../../stdlib/modules/).

| Source directory | Fragments |
| --- | --- |
| [Error storage](../../stdlib/modules/error/error_host.rv) | `error_host` |
| [Stream digest](../../stdlib/modules/hash/sha256_stream.rv) | `host_sha256_stream` |
| [Math bounds](../../stdlib/modules/math/bounds.rv) | `bounds_host` |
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
