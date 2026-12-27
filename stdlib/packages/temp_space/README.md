# temp_space

Create temporary files and directories. Import with `use sdk temp_space;`.

[API guide](../../../docs/api/temp_space.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Work in a temporary directory | `temp_space.directory`, `temp_space.directory_path`, `temp_space.file` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. Read the [native tests](../../../tests/programs/packages/temp_space_tests.rv) for boundary cases. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
