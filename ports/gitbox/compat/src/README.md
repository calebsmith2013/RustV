# Gitbox compatibility implementation

[lib.rs](lib.rs) is generated from [client.rv](../client.rv). It exports the
interface used by existing Rust consumers and adapts receipt file access
to the independent client.
[main.rs](main.rs) supplies the command-line entry. [Archive handling](archive.rs),
[research exports](research.rs) and [Parquet output](parquet_export.rs)
connect callers to the port and SDK. See [the compatibility checks](../tests/README.md)
before changing public types.

[digests.rs](digests.rs) is a checked translation of the RustV digest
routines shared by the client and its build script. The standalone crate
can verify receipts and name its worker cache without an installed SDK.
Follow the same regeneration instructions as the storage adapters.

The [storage adapters](../../storage/host/README.md) are the source of
`filter_receipt.rs`, `research_policy.rs` and `shard_api.rs`. Regenerate
them there and run `make check-gitbox-storage-sources` from the repository
root before publishing the client.
