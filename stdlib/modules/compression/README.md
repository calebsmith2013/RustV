# In-memory compression workers

[Public calls](../../../docs/api/compression.md) accept bytes. The
[core module](../../../core/compression/compression.rv) checks levels and
budgets and [the adapter](adapter.rv) allocates each operation's workspaces.
Native applications run the work on the blocking pool. Compiled web apps
and the playground run it on their existing worker.

[The gzip adapter](gzip_memory.rv) also backs the
[gzip package](../../packages/gzip/README.md). Snappy and Zstandard call
the [same kernels](../../../core/compression/README.md) as Parquet.
Run `python3 tools/contracts.py stdlib.compression` with a built SDK.
