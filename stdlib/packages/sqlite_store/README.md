# sqlite_store

Commit a batch of SQLite changes. Import with `use sdk sqlite_store;`.

[API guide](../../../docs/api/sqlite_store.md) · [module index](../../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Create and update a counter | `sqlite_store.change`, `sqlite_store.create`, `sqlite_store.apply` |
| [Copy a committed snapshot](../../../docs/api/sqlite_store.md#sqlite_storebackup) | `sqlite_store.backup` |
| [Upgrade a database in steps](../../../docs/api/sqlite_store.md#upgrade-a-database-in-steps) | `sqlite_store.migration`, `sqlite_store.migrate` |

Check [Cargo.toml](Cargo.toml) for the package boundary and [lib.rv](lib.rv) for the implementation. See the [SDK package index](../README.md) for the other bundled packages.

The [native checks](../../../tests/programs/packages/sqlite_store_tests.rv)
exercise this adapter. Run `python3 tools/contracts.py stdlib.sdk_records --stage 2`
for [end-to-end package checks](../../../tests/contracts/stdlib/sdk_records.rv).

Check the package examples from the repository root with `python3 tests/sdk/docs_api.py --check` after building the native SDK.
