# Gitbox storage

Gitbox applications import `use sdk gitbox_storage;` to store and reuse Parquet
exports. [lib.rv](lib.rv) exposes packing, verified indexes, checkout cleanup,
research filtering and receipt handling. File operations that can block run on
a worker. Await the result before starting another transaction on the same root.

Load a fresh index after a write. `packed_candidate` checks for a possible
profile match. Use `stable_part` for a known commit or `packed_path` for an
export fingerprint before reusing a file. Both recheck the saved identities.
A changed file is an error, so rebuild the index before retrying.

| Source | Responsibility |
| --- | --- |
| [binary.rv](binary.rv) | Build a binary synopsis for training data |
| [checkouts.rv](checkouts.rv) | Decide which checkouts qualify for cleanup |
| [metadata.rv](metadata.rv) | Encode shard manifests and recovery journals |
| [receipts.rv](receipts.rv) | Encode filtered export records in canonical order |
| [research.rv](research.rv) | Apply the research policy to retained text |
| [host/](host/README.md) | Connect these operations to the filesystem, Git and Parquet |

The [SDK package](../../../stdlib/packages/gitbox_storage/Cargo.toml) uses the
shared native library bootstrap. See [the example](../examples/research_export.rv)
and [port tests](../../../tests/gitbox/README.md) for complete workflows.
