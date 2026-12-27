# Parquet file adapters

Use `use std parquet;` in an application. The [public API](../../docs/api/parquet.md)
has schema constructors, JSON rows, metadata and paginated reads. The
[portable RustV module](../../core/parquet/README.md) owns the format, page
limits and row semantics. This folder connects those operations to files.

| RustV source | Responsibility |
| --- | --- |
| [lib.rv](lib.rv) | Dispatch to file workers, sync a completed temporary file and publish it |
| [browser.rv](browser.rv) | Seek on one open handle and decode selected columns with [Snappy](../snap/README.md) or [Zstandard](../zstd/README.md) |
| [writer.rv](writer.rv) | Stream batches and page data, then write the file footer |
| [storage.rv](storage.rv) | Transfer exact typed records between managed files without converting them to JSON |

The internal storage writer requires a fresh empty file at position zero.
A text projection is useful for inspecting keys. Use complete records with
an identical schema to create a shard. Finish the writer, sync the returned
file and publish the completed shard from the owning transaction.

Run `make check-parquet-host` from the repository root to exercise short
and interrupted writes. After `make compiler build/rustv2`, run
`python3 tools/contracts.py stdlib.parquet_records --stage 2 --cases 128`
for [file and projection checks](../../docs/contract-tests.md#check-parquet-pages).
