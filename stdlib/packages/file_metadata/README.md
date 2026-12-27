# file_metadata

Inspect a local file entry. Import with `use sdk file_metadata;`.

[API guide](../../../docs/api/file_metadata.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Distinguish a missing entry from an error | `file_metadata.inspect` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

The [native checks](../../../tests/programs/packages/file_metadata_tests.rv)
exercise this adapter. Run `python3 tools/contracts.py stdlib.sdk_records --stage 2`
for [end-to-end package checks](../../../tests/contracts/stdlib/sdk_records.rv).

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
