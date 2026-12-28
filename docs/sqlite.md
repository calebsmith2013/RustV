# SQLite snapshots

Use `use sdk sqlite;` to read an existing SQLite file without compiling
a database driver in the application. The full SDK compiles its RustV driver
and the bundled SQLite engine once. The [standalone SDK](toolchain.md#use-packages-in-a-standalone-command)
links system SQLite for programs that use the database packages.
For SDK builders with package selection, request `--package sqlite`.
The compiler resolves it from `packages/libsqlite.rlib`.
The separate development package [`sqlite_store`](api/sqlite_store.md)
creates databases, commits checked batches and [upgrades the schema](api/sqlite_store.md#upgrade-a-database-in-steps) in one transaction. A reader can keep using just `sqlite`.

```rustv
use sdk sqlite;
use std json;

fn prices(path store, text label) -> result<list<json.Value>> {
    let query = "SELECT label,price FROM products WHERE label=?1";
    let lookup = await_rust(sqlite.read_snapshot(store, query, [json.value(label)?], 20, 65536))?;
    if lookup.user_version != 1 { return err("unknown catalogue format"); }
    return ok(lookup.rows);
}
```

## API

Pass an existing regular database path, one read-only SQL statement, a
list of positional JSON scalar parameters, a maximum row count and a
maximum byte count. With no parameters use `list<json.Value>()`.
Use placeholders for data and supply SQL from the application.

The returned snapshot contains `application_id` and `user_version` as
unsigned 32-bit header values and `rows` as a list of JSON objects. The
worker opens a read-only connection with a two-second busy timeout and
reads the header and result within one transaction. Parent directory
aliases work on Unix. A symlink in place of the database is rejected.
SQLite may use its usual shared memory files in WAL mode. Keep database
sidecars together when preparing a consistent copy.

- Bind JSON null, text, booleans, signed 64-bit integers and real numbers.
  Booleans bind as 0 or 1. Objects, arrays and oversized integers fail.
- Use unique result column names. SQL NULL maps to JSON null. Return UTF-8
  text, integers and finite real numbers. Use `hex(column)` to read a
  BLOB as text.
- Exceeding either limit fails the whole request. The byte budget covers
  the compact JSON array, including brackets, commas and string escapes.
  The empty array takes two bytes. The limits govern returned data.
  Keep queries and their working sets bounded in the application.
- Writes, multiple statements, attachment of another database and
  schema changes fail. This package exposes no write or migration API.

Run `python3 tests/library/sqlite_snapshot.py build/rustv0 build/rustv1` on a
native development SDK. The test creates its own database and checks both
successful and rejected reads, including an uncommitted WAL update.
