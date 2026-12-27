# directory_tree

Traverse a directory tree. Import with `use sdk directory_tree;`.

[API guide](../../../docs/api/directory_tree.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| List nested entries | `directory_tree.open`, `directory_tree.next` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. Read the [native tests](../../../tests/programs/packages/directory_tree_tests.rv) for boundary cases. See the [SDK package index](../README.md) for the other bundled packages.

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
