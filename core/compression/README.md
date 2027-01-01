# Shared compression and archive code

[`std compression`](../../docs/api/compression.md) exposes bounded in-memory gzip, DEFLATE, XZ, Snappy and Zstandard calls. [The public module](compression.rv) checks requested limits and levels before handing buffers to [the worker](../../stdlib/modules/compression/README.md).

[Checksums](checksum.rv), [DEFLATE output](deflate.rv) and [inflate](inflate.rv)
support [gzip](../../docs/api/gzip.md) and [ZIP](../../docs/api/zip_writer.md).
[ZIP layout](zip_layout.rv) validates stored offsets and lengths before
the reader or writer uses them. [The archive adapter](library_archive.rv)
shares this logic with SDK packaging.

[Snappy](snappy.rv) and the [Zstandard reader](zstd_read.rv) and
[writer](zstd_write.rv) also handle Parquet pages. Check framing,
truncation and output budgets with the
[compression contracts](../../docs/contract-tests.md#check-compression-kernels).

[XZ framing](xz.rv) checks the index before allocating the result.
[The LZMA2 reader](lzma2.rv) borrows the current block as its history.
[The encoder](xz_write.rv) bounds each independent chunk by its stored
size. The three files share the checksum and little-endian helpers.
