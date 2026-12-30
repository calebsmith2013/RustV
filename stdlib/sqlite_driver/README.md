# SQLite driver

The [native RustV adapter](lib.rv) connects two SDK packages to SQLite. Use the [snapshot reader](../../docs/api/sqlite.md) to inspect
an existing database and the [transaction writer](../../docs/api/sqlite_store.md)
to create a database or apply a batch of changes.

The driver owns each SQLite connection and prepared statement on one thread.
Row values borrow the current statement until the next step. Copy a value
before advancing when it must outlive the row. The [database policy](../../core/database/sqlite_policy.rv)
sets the startup operations, wait limits and transaction budget.

The full SDK bundles SQLite 3.54.1 directly into the driver library. The
[standalone SDK](../../docs/toolchain.md#use-packages-in-a-standalone-command)
uses [native RustV declarations](system.rv) and requires a thread-safe
system SQLite 3.37 or newer. Both paths share the same driver and declarations. The package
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

## Updating the bundled engine

`sqlite3.c.xz` contains the unmodified public-domain `sqlite3/sqlite3.c`
from `libsqlite3-sys` 0.39.1 (archive SHA-256
`14a5f01b87b92705d07b433c06f96cbc764637d81a0bffb5734ce17cf0f9a2b3`).
The engine implements SQL, locking and file access in C. The build uses
the [RustV feature list](../../core/database/sqlite_build.rv) and
[tool adapter](../../tools/sqlite_build.rv). No registry crate supplies
the current bindings. Only the 0.0.2 offline extension reuses an older
reader's precompiled engine.

When updating SQLite, check the published amalgamation and license,
compare `system.rv` with its header and retain the original C bytes.
Compress with `lzma.compress(data, format=lzma.FORMAT_XZ, preset=6)`
in Python. Update [NOTICE.txt](NOTICE.txt), both SHA-256 values and the size in
[sqlite_source.py](../../tools/sqlite_source.py). Run
`python3 tests/sdk/vendor_sources.py` and
`python3 tools/contracts.py stdlib.sqlite stdlib.sqlite_system stdlib.sdk_records --stage 2`.
Verify a portable data kit and an upgrade from an older kit.
