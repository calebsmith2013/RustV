# Gitbox storage adapters

The [package entry point](../lib.rv) links these native RustV modules into
`gitbox_storage`. The build produces all intermediate Rust files under
`build/`. The package forbids unsafe code.

- [shard.rv](shard.rv) packs, retires and recovers Parquet parts.
  [shard_api.rv](shard_api.rv) defines the shard types, file identities and
  lookup rules. [metadata.rv](metadata.rv) binds the RustV record codecs.
- [filter_receipt.rv](filter_receipt.rv) validates and persists decisions.
  [receipt_json.rv](receipt_json.rv) connects receipt validation to the JSON
  codec. [research_policy.rv](research_policy.rv) versions the policy and
  [research.rv](research.rv) evaluates it.
- [binary.rv](binary.rv) handles file types and UTF-16 text.
  [advertisement.rv](advertisement.rv) reads an advertised Git HEAD.
  [checkout.rv](checkout.rv) checks checkout identities around cleanup.

## Standalone client

The [Gitbox bindings](../../compat/README.md) reuse `filter_receipt.rv`,
`research_policy.rv` and `shard_api.rv` directly. Their
[entry point](../../compat/client.rv) supplies file sampling for Rust callers.
The SDK supplies the same interface through its own file API.

Run `make check-gitbox-storage-sources` to compare the standalone client,
SDK projections and independent importer. For an updated client outside
the checkout, run `make gitbox-client GITBOX_CLIENT_OUT=build/new-client`
with a fresh directory. Both commands generate the bindings from these
sources.

Run `make check-gitbox` to exercise the resulting worker. Changes to a stored
format also need the compatibility and recovery tests described in the
[verification guide](../../../../PROJECT-CONTEXT/verification.md).
