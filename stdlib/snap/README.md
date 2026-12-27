# Snappy page adapter

[lib.rv](lib.rv) exposes [raw blocks](raw.rv) and reports invalid length
prefixes or insufficient output space. The adapter supplies buffers for the
[Snappy codec](../../core/compression/snappy.rv). The
[Parquet adapter](../parquet/README.md) uses the raw page interface.
Check overlap and page boundaries with the
[compression contracts](../../docs/contract-tests.md#check-compression-kernels).
