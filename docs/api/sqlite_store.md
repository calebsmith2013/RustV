# Commit a batch of SQLite changes

Import `use sdk sqlite_store;` in the [standalone SDK](../toolchain.md#use-packages-in-a-standalone-command) to use system SQLite. The full SDK and portable kits built with `--package sqlite_store` include their own engine. Select [`sqlite`](sqlite.md) as well if your application reads snapshots. Keep the SQL in the application and pass variable data through parameters. This API expects a trusted private directory, a trusted schema and application-owned statements.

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

Build a new database beside its destination, then publish it without replacing an existing file. RustV checks the staging file against its original open handle before publication. Keep the directory private and stable throughout creation. Pass a nonempty list of table and index creation statements plus any initial changes. Supply `list<sqlite_store.Change>()` for an empty seed. Use a fresh file name without recovery sidecars.

### `sqlite_store.apply`

Check the application ID and schema version inside an immediate transaction on an existing regular file. Commit the nonempty change list together or roll back on error. Changes reached through triggers or views are unsupported. Foreign key enforcement is on. The receipt lists each direct change count, the connection's last insert rowid after each change, and the total SQLite change count. The last insert rowid can be unchanged after an update or delete.

Creation and updates run on a worker. A batch accepts at most 512 statements, 16 MiB of SQL and parameter data and one million changes reported by SQLite. Strings count as UTF-8 bytes and other parameters count as eight bytes. Writers wait up to one second for a busy database. A progress callback checks a five-second budget every 10,000 SQLite instructions. It cannot interrupt a blocked filesystem call.

A batch keeps up to eight prepared statements for data changes. For
repeated inserts, reuse the exact SQL text and supply new values through
parameters. The byte limit counts each change, including repeated SQL.
A failed execution rolls back the batch. Migration steps have separate
caches.

## Back up a live database

The example saves a snapshot in a temporary directory, deletes the original
row and reads it back from the copy. It prints `snapshot verified` on success.

```rustv
use sdk sqlite;
use sdk sqlite_store;
use std fs;
use std json;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path, "source.db");
    let target = fs.join(work.path, "copy.db");
    let schema = ["CREATE TABLE notes(name TEXT NOT NULL)"];
    let name = json.value("original")?;
    let seed = sqlite_store.change("INSERT INTO notes VALUES(?1)", [name], 1);
    await_rust(sqlite_store.create(file, 42, 1, schema, [seed]))?;
    let size = await_rust(sqlite_store.backup(file, target, 1048576))?;
    let edit = sqlite_store.change("DELETE FROM notes", [], 1);
    await_rust(sqlite_store.apply(file, 42, 1, [edit]))?;
    let saved = await_rust(sqlite.read_snapshot(target, "SELECT name FROM notes", [], 1, 256))?;
    if size == 0 || list_len(saved.rows) != 1 || json.get(saved.rows[0], "name") != some(name) {
        return err("unexpected snapshot");
    }
    print("snapshot verified");
    return ok(());
}
```

### `sqlite_store.backup`

Call `let size = await_rust(sqlite_store.backup(source,target,67108864))?;`
with two paths to copy a nonempty SQLite database of up to 64 MiB.
The result is the number of bytes in the snapshot. Use a new name
in a trusted, stable directory. The call refuses to replace a file
or publish beside an existing journal, WAL or shared memory file.

The worker opens one read transaction on the source and copies the main
database, including committed WAL pages. The source can stay open. The
copy excludes changes committed after the snapshot began. A long read
can hold up other writers in rollback journal mode. The limit covers
all database pages, including free space. It excludes temporary journal
files. A five-second time budget is checked between groups of up to 128
pages and before accepting the final group. A blocked filesystem call
can outlast that budget.

## Upgrade a database in steps

The migration API is available in 0.1.0. A task app needs a tag table
in version 2 and a search index in version 3.
The example creates a version 1 database in a temporary folder, installs
both versions, then opens a fresh snapshot. Include `sqlite_store` and
`sqlite` in the SDK. The snapshot should report version 3 and the first
receipt should report one inserted tag.

```rustv
use sdk sqlite;
use sdk sqlite_store;
use std fs;
use std json;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path,"tasks.db");
    let base = ["CREATE TABLE tasks(id INTEGER PRIMARY KEY, title TEXT)"];
    let _ = await_rust(sqlite_store.create(file,42,1,base,[]))?;

    let tag = sqlite_store.change("INSERT INTO tags VALUES(?1)",[json.value("work")?],1);
    let tags = sqlite_store.migration(2,["CREATE TABLE tags(label TEXT NOT NULL)"],[tag]);
    let lookup = sqlite_store.migration(3,["CREATE UNIQUE INDEX labels ON tags(label)"],[]);
    let receipts = await_rust(sqlite_store.migrate(file,42,1,[tags,lookup]))?;
    let saved = await_rust(sqlite.read_snapshot(file,"SELECT label FROM tags",[],4,512))?;
    print(int_text(saved.user_version));
    print(int_text(receipts[0].total_changes));
    ok(())
}
```

### `sqlite_store.migration`

Describe one [migration](../api-types.md#sqlite_storemigration) with its
destination version, a list of schema statements and a list of bound
changes. Each version needs at least one operation. Schema statements run
first. Use `CREATE TABLE` and
`CREATE INDEX`, then populate the tables with parameterized changes.
For a data copy, use `INSERT INTO … SELECT …` with the expected row count.
Upgrades reject `CREATE TABLE … AS SELECT` to keep every copy in that check.
For a data-only version, pass an empty schema list. The package rejects
`ALTER TABLE`, `DROP`, transaction commands and application-supplied pragmas.

### `sqlite_store.migrate`

Pass an existing regular file, its expected nonzero application ID, its
**current** version and the remaining steps in order. Version numbers are
unsigned 32-bit values. The first step advances the current version by one
and every later step advances the previous version by one. Empty plans,
gaps, repeats and overflow fail before opening the file.

The writer takes an immediate transaction and checks both header values
under the lock. All steps share the batch limits of 512 statements,
16 MiB of SQL and parameter data and one million changed rows. The new
version is written after the last step. A successful commit returns one
[receipt](../api-types.md#sqlite_storereceipt) per step in plan order.
Each receipt counts changes in that step alone. The connection's last
insert ID can carry over from a previous step.

If a statement, affected-row check or commit fails, SQLite rolls back
the whole transaction, including the header. Read a new snapshot before
retrying. If a second writer has advanced the version, rebuild the plan
from that version. Keep a backup before upgrading a production database.

## Revise a schema and its journal

The [migration command](../databases.md#migrate-a-project-database) uses a separate revision API for table and index definitions, including renames and drops. Each call advances the file generation by one. A logical rollback also advances the generation, so a stale writer cannot reuse an earlier version.

```rustv
use sdk sqlite;
use sdk sqlite_store as store;
use std fs;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path, "library.sqlite");
    let schema = ["CREATE TABLE books(id INTEGER PRIMARY KEY, name TEXT)",
                  "CREATE TABLE journal(version INTEGER PRIMARY KEY)"];
    let insert = store.change("INSERT INTO journal VALUES(1)", [], 1);
    let _ = await_rust(store.create_revision(file, 321, schema, [insert]))?;
    let rename = ["ALTER TABLE books RENAME COLUMN name TO title"];
    let edit = store.change("UPDATE journal SET version=2 WHERE version=1", [], 1);
    let _ = await_rust(store.revise(file, 321, 1, rename, [edit]))?;
    let snapshot = await_rust(sqlite.read_snapshot(file, "SELECT title FROM books", [], 1, 256))?;
    print(int_text(snapshot.user_version));
    ok(())
}
```

```text
2
```

### `sqlite_store.create_revision`

Create a new file at generation one with a nonzero application ID. The complete revision must commit before publication. An existing file is never replaced.

### `sqlite_store.revise`

Check the current application ID and generation under an immediate lock. Run at least one schema definition, then the bound row changes. The definitions, required row counts and next generation commit together. Use one statement per definition. The usual limits of 512 operations, 16 MiB and one million row changes apply. Treat destructive schema changes as trusted code and take a backup first.
