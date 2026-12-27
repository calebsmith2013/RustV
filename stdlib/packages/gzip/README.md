# gzip

Compress and expand gzip data. Import with `use sdk gzip;`.

[API guide](../../../docs/api/gzip.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Prepare a compressed representation | `gzip.compress`, `gzip.decompress` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. Read the [native tests](../../../tests/programs/packages/gzip_tests.rv) for boundary cases. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
