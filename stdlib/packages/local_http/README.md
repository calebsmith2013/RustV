# local_http

Serve a page on loopback. Import with `use sdk local_http;`.

[API guide](../../../docs/api/local_http.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Answer one request | `local_http.listen`, `local_http.page`, `local_http.next` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

The [native checks](../../../tests/programs/packages/local_http_tests.rv)
exercise this adapter. Run `python3 tools/contracts.py stdlib.sdk_records --stage 2`
for [end-to-end package checks](../../../tests/contracts/stdlib/sdk_records.rv).

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
