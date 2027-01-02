# Build SQL and read results

Use `std db` to build statements and handle nullable text. Choose a [database driver](../databases.md) to run the statement. These examples work offline.

## Define a table

The [migration command](../databases.md#migrate-a-project-database) calls `change()` in each migration file. Keep the import and `change()` in the file. The `main` function below lets you try the same definition as a standalone program.

```rustv
use std db as s;

fn change() -> list<s.Change> {
    let dates = s.timestamps();
    [
        s.table("authors", [s.string("email")]),
        s.unique_index("authors", ["email"]),
        s.create_table("books", [
            s.id(),
            s.references("author_id", "authors"),
            s.varchar("title", 200),
            s.default_text(s.string("language"), "en"),
            s.default_int(s.integer("edition"), 1i64),
            s.nullable(s.bigint("catalog_number")),
            s.nullable(s.date("published")),
            s.nullable(s.datetime("last_read")),
            s.nullable(s.binary("cover")),
            s.nullable(s.long_text("notes")),
            s.default_decimal(s.decimal("price", 10, 2), "0.00"),
            s.default_bool(s.boolean("available"), true),
            ..dates
        ]),
        s.index("books", ["author_id", "title"])
    ]
}

fn main() -> result<unit> {
    for sql in s.schema_sql(s.Dialect::Postgres, change())? { print(sql); }
    ok(())
}
```

### `db.schema_sql`

Return validated statements in declaration order without trailing semicolons.

### `db.table`

Create a table with a generated `id` before your columns and insertion timestamps after them. The automatic names must remain free. Its inverse drops the entire table.

### `db.create_table`

Create a table with exactly the listed columns. Supply at least one. Columns are required by default. The same identifier rules apply to tables, indexes and columns. The migration history name `rustv_schema_migrations` is reserved.

### `db.id`

Declare a generated primary key named `id`. This uses a 64-bit identity, auto-increment or SQLite integer primary key. Use it only when creating a table.

### `db.string`

Declare a string of up to 255 characters. SQL Server measures the limit in UTF-16 units. SQLite does not enforce the declared length.

### `db.varchar`

Set the string length explicitly from 1 to 4000. Database-specific row and index width limits still apply.

### `db.long_text`

Store long text. Use a bounded string for a portable index key.

### `db.integer`

Declare an integer in the signed 32-bit range. SQLite uses its integer affinity.

### `db.bigint`

Declare a signed 64-bit integer.

### `db.boolean`

Store a truth value as a boolean, SQL Server bit or SQLite integer.

### `db.decimal`

Declare a decimal with 1 to 38 digits of precision and a scale from 0 through the smaller of the precision and 30. SQLite uses numeric affinity. It cannot guarantee exact fixed-scale storage.

### `db.date`

Declare a calendar date. SQLite uses text.

### `db.datetime`

Declare a local date and time without a time zone. SQLite uses text.

### `db.binary`

Store a variable-length sequence of bytes. Use other fields for portable index keys.

### `db.references`

Declare a foreign key to the named table's `id`. Create the parent first. For example, `db.references("author_id", "authors")` uses the column name you supply. MySQL receives an explicit supporting index.

### `db.timestamps`

Return `created_at` and `updated_at` with a `CURRENT_TIMESTAMP` default. The application must set `updated_at` on later writes. SQLite cannot add these clock defaults to an existing table.

### `db.nullable`

Permit null values. The default for an omitted value is independent of nullability.

### `db.default_text`

Give a bounded string a literal default. Apostrophes are escaped for the selected dialect. NUL and backslash are rejected to keep the literal independent of server escape settings.

### `db.default_int`

Supply a signed `i64` value for an integer or bigint. The default must fit the selected type.

### `db.default_bool`

Supply a boolean default. The renderer selects `TRUE` and `FALSE` on PostgreSQL and numeric flags elsewhere.

### `db.default_decimal`

Supply decimal text that fits the column exactly. The renderer checks it with [`decimal.fit`](decimal.md#store-and-compare-amounts) and emits a numeric literal at the declared scale.

### `db.index`

Create an index with a name derived from the table and ordered columns. Use `db.revert` to remove it without spelling the generated name.

### `db.unique_index`

Create an index that enforces uniqueness across the selected columns. Databases differ in their treatment of nulls in a unique index.

## Change an existing table

Keep the original definition when removing a column that has a foreign key or a named default. The inverse can then drop its constraint. The example uses the same value to produce both migrations.

```rustv
use std db;

fn profile() -> list<db.Change> {
    let fields = db.add_columns("users", [
        db.nullable(db.string("nickname")),
        db.default_int(db.integer("points"), 0i64)
    ]);
    [
        ..fields,
        db.add_column("users", db.nullable(db.date("birthday"))),
        db.add_index("users", "by_nickname", ["nickname"], false)
    ]
}

fn main() -> result<unit> {
    let edits = [
        ..profile(),
        db.rename_column("users", "nickname", "display_name"),
        db.rename_table("users", "members")
    ];
    for sql in db.rollback_sql(db.Dialect::SqlServer, edits)? { print(sql); }
    ok(())
}
```

### `db.add_column`

Add one column. For a populated table, permit nulls or supply a default appropriate to the existing rows.

### `db.add_columns`

Return an ordered list of additions. Return it directly or spread it into another change list with `..`.

### `db.rename_table`

Rename a table and record the opposite rename. Existing index and constraint names remain unchanged.

### `db.rename_column`

Rename a column within a table. The inverse uses the new name to find it again.

### `db.add_index`

Supply a table, explicit index name, column list and uniqueness flag. Use distinct names across tables for portability. For a table created in the selected files, the MySQL planner checks the [InnoDB limits](https://dev.mysql.com/doc/refman/8.4/en/innodb-limits.html) of 1017 columns, 64 secondary indexes and 3072 bytes per key. This includes the indexes supporting references. The calculation uses four bytes per character for `utf8mb4` and the [storage sizes of the other fields](https://dev.mysql.com/doc/refman/8.4/en/storage-requirements.html). Server settings can impose lower limits.

## Undo or remove definitions

When possible, undo a known definition. If you only have its name, supply an explicit inverse or leave the operation irreversible. This example restores the index definition and removes a scratch table permanently.

```rustv
use std db;

fn main() -> result<unit> {
    let index = db.add_index("users", "by_email", ["email"], true);
    let remove = db.reversible(db.remove_index("users", "by_email"), index);
    let additions = [
        db.add_column("users", db.nullable(db.string("tag"))),
        db.index("users", ["tag"])
    ];
    let undo = db.revert_all(additions);
    let changes = [
        remove,
        db.revert(remove),
        ..undo,
        db.remove_column("users", "obsolete"),
        db.drop_table("scratch")
    ];
    for sql in db.schema_sql(db.Dialect::SQLite, changes)? { print(sql); }
    ok(())
}
```

### `db.remove_index`

Remove a named index. This operation alone has no inverse. Where possible, use `db.revert(db.add_index(...))` to retain its definition.

### `db.remove_column`

Drop a column and its contents. Remove dependent indexes first. For a column with a generated constraint, use `db.revert` on its original addition before renaming it.

### `db.drop_table`

Drop the table and all its contents. Remove referencing foreign keys first. The operation has no automatic inverse.

### `db.reversible`

Pair a forward operation with a custom backward operation, for example `db.reversible(db.remove_index("users", "by_email"), db.add_index("users", "by_email", ["email"], true))`. Both are validated. A schema inverse cannot recover deleted data.

### `db.revert`

Make a known inverse the new forward operation. A change without an inverse fails planning.

### `db.revert_all`

Reverse both the order and direction of a list. Indexes created after a column are removed before it.

## Review the SQL

Planning is offline. The planner follows known definitions and their dependencies across the selected files. Objects outside that range may already exist. The server still checks its catalog, stored data and permissions when you apply the plan.

```rustv
use std db;

fn main() -> result<unit> {
    let create = [db.table("titles", [db.string("name")])];
    let rename = [db.rename_column("titles", "name", "title")];
    let files = [("1_create_titles", create), ("2_rename", rename)];
    let plans = db.schema_plans(db.Dialect::SQLite, files)?;
    if plans[0] != db.schema_plan(db.Dialect::SQLite, create)? {
        return err("unexpected first migration");
    }
    for (up, down) in plans {
        for sql in up { print(sql); }
        if !is_some(down) { print("Irreversible"); }
    }
    for sql in db.rollback_sql(db.Dialect::SQLite, rename)? { print(sql); }
    ok(())
}
```

```text
CREATE TABLE "titles" ("id" INTEGER PRIMARY KEY, "name" VARCHAR(255) NOT NULL, "created_at" TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP, "updated_at" TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP)
ALTER TABLE "titles" RENAME COLUMN "name" TO "title"
ALTER TABLE "titles" RENAME COLUMN "title" TO "name"
```

### `db.schema_plans`

Plan up to 1024 named migrations in order. Each needs 1 to 126 changes. Each direction has a 16 MiB budget across the selected range. A statement can contain at most 256 KiB, and SQL Server also limits it to 4000 UTF-16 units. Diagnostics identify the file and change.

### `db.schema_plan`

Return the forward SQL and an optional list of rollback statements for one migration. If any operation lacks an inverse, the whole rollback list is absent.

### `db.rollback_sql`

Return the rollback statements in execution order. A missing inverse fails the entire request.

## Configure a loopback endpoint

Validate settings at the edge of your application. Keep passwords separate. Constructing a record directly is useful in tests where a driver needs to reject an invalid configuration.

```rustv
use std db;

fn main() -> result<unit> {
    let config = db.local(5432, "reader", "catalog", 30000)?;
    let expected = db.Config(5432, "reader", "catalog", 30000);
    if config != expected { return err("invalid settings"); }
    print(config.database);
    ok(())
}
```

```text
catalog
```

### `db.local`

Validate a TCP port from 1 through 65535 and a timeout of 1 through 300000 milliseconds. The database and user names must be nonempty, free of C0 and C1 controls and DEL, and at most 128 UTF-8 bytes each. PostgreSQL and MySQL use `127.0.0.1`.

### `db.Config`

Construct an unchecked record of port, user, database and timeout. The drivers validate it again before connecting.

## Choose a TLS endpoint

The following program validates the configuration offline. Use the resulting record with the [encrypted database calls](../databases.md#connect-with-verified-tls).

```rustv
use std db;

fn main() -> result<unit> {
    let peer = db.remote("sql.example.org", 5432, "reader", "catalog", 30000, none())?;
    if peer != db.Remote("sql.example.org", peer.config, none()) { return err("unexpected endpoint"); }
    print(peer.hostname);
    print(peer.config.database);
    ok(())
}
```

```text
sql.example.org
catalog
```

### `db.remote`

Pass a bare ASCII DNS name or IP literal, the four [local settings](#configure-a-loopback-endpoint) and an optional root certificate. Write IPv6 without brackets. Omit the URL scheme, credentials, port suffix and trailing dot. DNS names allow letters, digits and interior hyphens with a maximum of 63 bytes per label and 253 bytes overall. The last label cannot be all digits.

`none()` uses the bundled trust roots. `some(bytes)` selects one DER CA certificate of 1 through 65536 bytes in their place. Configuration checks its length. The TLS client parses the certificate when connecting.

### `db.Remote`

Construct an unchecked record of `hostname`, `config` and `authority`. The driver validates the record again before opening a socket. A password is a separate argument.

## Keep values out of SQL

Use a fixed SQL template for expressions. For identifiers chosen by an application, quote one segment at a time and check that the caller may access it. Provide the value separately for binding.

```rustv
use std db;

fn main() -> result<unit> {
    let dialect = db.Dialect::Postgres;
    let field = db.identifier(dialect, "title")?;
    let parameter = db.placeholder(dialect, 1)?;
    let sql = "SELECT " + field + " FROM books WHERE id = " + parameter;
    let unchecked = db.Statement(sql, [some("42")]);
    let checked = db.statement(unchecked.sql, unchecked.values)?;
    print(checked.sql);
    ok(())
}
```

```text
SELECT "title" FROM books WHERE id = $1
```

### `db.identifier`

Quote a 1 to 63 byte name made of ASCII letters, digits and underscores. A leading digit, qualified name, space or quote fails. SQL Server uses brackets, MySQL uses backticks and PostgreSQL and SQLite use double quotes.

### `db.placeholder`

Return the parameter marker at a one-based position up to 1024. PostgreSQL uses `$1`, SQL Server uses `@p1` and MySQL and SQLite use `?`.

### `db.Statement`

Pair arbitrary SQL text with ordered nullable values. Use `db.statement` to validate limits before handing it to another function.

### `db.statement`

Reject a blank statement, SQL over 256 KiB, more than 1024 parameters, zero bytes in the text or a combined size over 4 MiB. The wrapper preserves SQL syntax as supplied. The database parses it and checks parameter use. Keep untrusted data out of the SQL string.

## Create and edit records

Choose a table and key in application code. Put user input into the values. The update places the selector after all replacement values.

```rustv
use std db;

fn main() -> result<unit> {
    let dialect = db.Dialect::SqlServer;
    let add = db.insert_row(dialect, "books", ["id", "title"], [some("7"), some("Moss")])?;
    let read = db.select_by(dialect, "books", ["title"], "id", "7")?;
    let clear = db.update_by(dialect, "books", ["title"], [none()], "id", "7")?;
    let remove = db.delete_by(dialect, "books", "id", "7")?;
    for cmd in [add, read, clear, remove] { print(cmd.sql); }
    ok(())
}
```

```text
INSERT INTO [books] ([id], [title]) VALUES (@p1, @p2)
SELECT [title] FROM [books] WHERE [id] = @p1
UPDATE [books] SET [title] = @p1 WHERE [id] = @p2
DELETE FROM [books] WHERE [id] = @p1
```

### `db.insert_row`

Build an insert for one row. Supply the same number of columns and values. This and the other column-list builders require 1 to 1024 distinct names, ignoring ASCII case.

### `db.select_by`

Select named columns using a single equality predicate. The result may contain several rows. There is no implicit ordering or row limit.

### `db.update_by`

Assign new values to columns that match one key value. The selector takes the final parameter slot, leaving at most 1023 assignments. Every matching row may change.

### `db.delete_by`

Build a delete with one bound equality predicate. Choose a unique key if only one row should be removed.

## Distinguish missing data

A missing column is an error. A SQL null is a successful lookup with an absent value. An empty string remains an ordinary string.

```rustv
use std db;

fn main() -> result<unit> {
    let rows = db.Table(["title", "note"], [[some("Moss"), none()]], 1);
    let title = db.cell(rows, 0, "title")?;
    let note = db.cell(rows, 0, "note")?;
    let single = db.Table(["value"], [[note]], 1);
    print(option_unwrap_or(title, "untitled"));
    print(option_unwrap_or(db.scalar(single)?, "no note"));
    ok(())
}
```

```text
Moss
no note
```

### `db.Table`

Construct a table from column names, rows of nullable text and a command count. Keep every row the same width as the header.

### `db.cell`

Find a cell by zero-based row index and exact column label. Reject unknown or repeated labels, an out-of-range row or a row of the wrong width. Use SQL aliases to distinguish columns in a join.

### `db.scalar`

Require exactly one column, one row and one cell. Return the cell even when its value is null.
