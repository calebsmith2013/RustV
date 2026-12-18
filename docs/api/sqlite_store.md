# Commit a batch of SQLite changes

Use `use sdk sqlite_store;` with the 0.0.8 portable SDK or build a kit with `--package sqlite_store`. The kit includes the SQLite engine. Select [`sqlite`](sqlite.md) as well if your application reads snapshots. Keep the SQL in the application and pass variable data through parameters. This API expects a trusted private directory, a trusted schema and application-owned statements.

## Create and update a counter

Supply a new file path in an existing directory. The program initializes one table and one row, then increments the counter. Each statement expects one affected row. If the counter is missing the update fails. Run the example with a different file name each time.

```rustv
use sdk sqlite_store;
use std json;

fn main() -> result<unit> {
    let file = option_ok_or(list_first(args()), "expected a new SQLite file name")?;
    let schema = ["CREATE TABLE counts(label TEXT PRIMARY KEY, n INTEGER NOT NULL)"];
    let params = [json.value("visits")?];
    let seed = sqlite_store.change("INSERT INTO counts VALUES(?1, 0)", params, 1);
    await_rust(sqlite_store.create(file, 42, 1, schema, [seed]))?;
    let next = sqlite_store.change("UPDATE counts SET n=n+1 WHERE label=?1", params, 1);
    let receipt = await_rust(sqlite_store.apply(file, 42, 1, [next]))?;
    print(int_text(receipt.total_changes));
    return ok(());
}
```

The application ID must be nonzero. Both header values use unsigned 32-bit patterns. A header match identifies the expected file format. Restrict file access separately using operating system permissions.

### `sqlite_store.change`

Describe one insert, update or delete and the exact direct row count to require. Bind up to 128 scalar JSON values in placeholder order. Booleans use zero and one. Integers must fit signed 64-bit SQLite values. Use a separate change for each statement. Keep transaction control, pragma calls and result sets out of the SQL.

### `sqlite_store.create`

Build a new database beside its destination, then publish it without replacing an existing file. Pass a nonempty list of table and index creation statements plus any initial changes. Supply `list<sqlite_store.Change>()` for an empty seed. Use a fresh file name without recovery sidecars.

### `sqlite_store.apply`

Check the application ID and schema version inside an immediate transaction on an existing regular file. Commit the nonempty change list together or roll back on error. Changes reached through triggers or views are unsupported. Foreign key enforcement is on. The receipt lists each direct change count, the connection's last insert rowid after each change, and the total SQLite change count. The last insert rowid can be unchanged after an update or delete.

Creation and updates run on a worker. A batch accepts at most 512 statements, 16 MiB of SQL and parameter data and one million changes reported by SQLite. Strings count as UTF-8 bytes and other parameters count as eight bytes. Writers wait up to one second for a busy database. A progress callback checks a five-second budget every 10,000 SQLite instructions. It cannot interrupt a blocked filesystem call.
