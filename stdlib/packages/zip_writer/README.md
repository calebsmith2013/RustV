# zip_writer

Read and write ZIP archives. Import with `use sdk zip_writer;`.

[API guide](../../../docs/api/zip_writer.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Bundle a report | `zip_writer.entry`, `zip_writer.create` |
| Read files in memory | `zip_writer.read` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. Read the [native tests](../../../tests/programs/packages/zip_writer_tests.rv) for boundary cases. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
