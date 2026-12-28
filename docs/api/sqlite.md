# Read a SQLite snapshot

Use the [standalone SDK](../toolchain.md#use-packages-in-a-standalone-command), the full SDK or select `--package sqlite` in a [portable SDK](../portable-sdk.md). This package opens an existing database for reading. See [SQLite snapshots](../sqlite.md) for supported values and limits.

## Inspect a database schema

Pass an existing SQLite file as the first argument. This example prints the schema version and up to 50 table names. A bound parameter supplies the type of schema entry to select.

```rustv
use sdk sqlite;
use std json;

fn main() -> result<unit> {
    let file = option_ok_or(list_first(args()), "expected a database path")?;
    let query = "SELECT name FROM sqlite_schema WHERE type=?1 ORDER BY name LIMIT 50";
    let params = [json.value("table")?];
    let snapshot = await_rust(sqlite.read_snapshot(file, query, params, 50, 65536))?;
    print(int_text(snapshot.user_version));
    print(json.encode(json.value(snapshot.rows)?));
    return ok(());
}
```

### `sqlite.read_snapshot`

Read the file header and the rows of one parameterized query in a single transaction. The row and byte limits apply to the complete result. Crossing either limit fails the read. Use `await_rust` to obtain the result and `?` to propagate errors.
