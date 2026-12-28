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

The [Rust client](../../compat/README.md) accepts a prebuilt worker without a
RustV installation. Its copies of `filter_receipt`, `research_policy` and
`shard_api` are generated from this directory. The [client entry point](../../compat/client.rv)
uses the client's platform bindings for file sampling. The SDK supplies the
same interface through its own file API. After editing a RustV source,
regenerate these files from the repository root.

```sh
make build/rustv-import build/gitbox_client.rs build/gitbox_digests.rs
cp build/gitbox_digests.rs ports/gitbox/compat/src/digests.rs
cp build/gitbox_client.rs ports/gitbox/compat/src/lib.rs
for module in filter_receipt research_policy shard_api
do
    make "build/gitbox_host_$module.rs" &&
        cp "build/gitbox_host_$module.rs" "ports/gitbox/compat/src/$module.rs" || exit 1
done
make check-gitbox-storage-sources
```

Run `make check-gitbox` to exercise the resulting worker. Changes to a stored
format also need the compatibility and recovery tests described in the
[verification guide](../../../../PROJECT-CONTEXT/verification.md).
