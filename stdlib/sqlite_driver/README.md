# SQLite driver

The [native RustV adapter](lib.rv) connects two SDK packages to the bundled
SQLite engine. Use the [snapshot reader](../../docs/api/sqlite.md) to inspect
an existing database and the [transaction writer](../../docs/api/sqlite_store.md)
to create a database or apply a batch of changes.

The driver owns each SQLite connection and prepared statement on one thread.
Row values borrow the current statement until the next step. Copy a value
before advancing when it must outlive the row. The [database policy](../../core/database/sqlite_policy.rv)
sets the startup operations, wait limits and transaction budget.

The implementation calls SQLite through `libsqlite3-sys`. The package
interfaces use [RustV readers](../packages/sqlite/) and
[writers](../packages/sqlite_store/). The [architecture notes](../../PROJECT-CONTEXT/architecture.md)
describe callback and statement lifetimes.

After building the compiler, run the package checks from the repository root.

```sh
python3 tools/contracts.py stdlib.sqlite stdlib.sdk_records --stage 2 --cases 64
```
