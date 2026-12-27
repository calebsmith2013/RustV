# Zstandard stream and page adapters

[lib.rv](lib.rv) exposes the file and page interfaces used by JSON
snapshots and [Parquet](../parquet/README.md). The [portable kernels](../../core/compression/README.md)
own the format, checksums and compression tables.

| RustV source | What it does |
| --- | --- |
| [stream.rv](stream.rv) | Read frames, skip application markers and write complete blocks |
| [block_io.rv](block_io.rv) | Retry interrupted reads, short writes and flushes using the shared [I/O adapters](../modules/io/README.md) |
| [bulk.rv](bulk.rv) | Append a page at the end of an existing buffer without replacing its prefix |

A terminal read or block write failure can leave the underlying stream in
the middle of a frame. Discard the failed stream and start again on a fresh
source or sink. `finish` ends the current frame. The caller owns file sync
and publication.

Run `make check-codecs` at the repository root. With `zstd` installed, the
[exchange test](../../tests/library/zstandard.py) reads external frames and
checks encoded frames with the external decoder. See also the
[compression trials](../../docs/contract-tests.md#check-compression-kernels).
