# SQLite driver

The [native RustV adapter](lib.rv) connects two SDK packages to SQLite. Use the [snapshot reader](../../docs/api/sqlite.md) to inspect
an existing database and the [transaction writer](../../docs/api/sqlite_store.md)
to create a database or apply a batch of changes.

The driver owns each SQLite connection and prepared statement on one thread.
Row values borrow the current statement until the next step. Copy a value
before advancing when it must outlive the row. The [database policy](../../core/database/sqlite_policy.rv)
sets the startup operations, wait limits and transaction budget.

The full SDK calls the bundled engine through `libsqlite3-sys`. The
[standalone SDK](../../docs/toolchain.md#use-packages-in-a-standalone-command)
uses [native RustV declarations](system.rv) and requires a thread-safe
system SQLite 3.37 or newer. Both paths share the same driver. The package
interfaces use [RustV readers](../packages/sqlite/) and
[writers](../packages/sqlite_store/). The [architecture notes](../../PROJECT-CONTEXT/architecture.md)
describe callback and statement lifetimes.

A backup borrows the source and destination connections for the life of
the [SQLite backup handle](https://www.sqlite.org/c3ref/backup_finish.html).
Release the handle before using the destination again. The copy policy
checks the size before the first step and uses the same read transaction
to measure and copy pages.

Rust hosts in the [portable data profile](../../docs/portable-sdk.md)
use `--sdk-crate rustv_sqlite`. Prepare one statement with `statement`,
pass a fresh parameter slice to `repeat` for every write, and use
`query` to borrow a row at a time. A `progress` callback runs on the
owning thread. Return true to interrupt the operation. A nonpositive
interval removes it. Never call the same connection from the callback.
The [example](../../tests/programs/runtime/portable_consumer.rv)
round-trips a typed record through an in-memory backup.

After building the compiler, run the package checks from the repository root.

```sh
python3 tools/contracts.py stdlib.sqlite stdlib.sdk_records --stage 2 --cases 64
make standalone-sdk
build/standalone-sdk/rustv test examples/database/lending.rv
build/standalone-sdk/rustv test tests/programs/packages/sqlite_migrations.rv
```
