# Gitbox compatibility implementation

[client.rv](../client.rv) defines the public Rust interface for callers
and the file access used to validate receipts. [main.rv](main.rv)
forwards the command line to the worker. The
[worker adapter](worker.rv) resolves and verifies the embedded executable.

| Module | Role |
| --- | --- |
| [Archive](archive.rv) | Write archives and return their sizes |
| [Research](research.rv) | Apply the shared policy and report findings |
| [Parquet](parquet_export.rv) | Supply metadata, options and snapshot identities |
| [Shards](shards.rv) | Read verified indexes and forward storage transactions |
| [Receipt JSON](receipt_json.rv) | Read and write the canonical receipt document |

The [storage modules](../../storage/host/README.md) supply the other three
interfaces. The [source build and export](../README.md) generate the Rust
files, including the shared digest code. Change the RustV sources here and
run the [external tests](../tests/README.md) before changing public types.
