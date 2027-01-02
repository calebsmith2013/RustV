# Access SQL Server

Connect directly with SQL Server authentication and TDS 7.4 over verified TLS.
For HTTP services, use [Microsoft Data API builder](https://learn.microsoft.com/en-us/azure/data-api-builder/concept/rest/overview)
with SQL Server or Azure SQL. Both paths work in the full SDK and the
[Linux service SDK](../toolchain.md#build-a-linux-service-sdk). If you already own a
database connection, you can use the [TDS packet codec](#work-with-an-authenticated-tds-session).

## Query SQL Server directly

Use [project settings](../databases.md#connect-with-verified-tls) for the address,
trust anchor and password. Bind each value separately. The example prepares a query
offline. Call `lookup`, `on_session` or `save_and_read` with your own endpoint and
password to use a server.

```rustv
use std db;
use std mssql;
use std net;

fn batch(net.Connection stream, list<db.Statement> statements, bool require_one)
        -> result<list<db.Table>> {
    if require_one {
        let counts = [some(1); list_len(statements)];
        return mssql.execute_checked_transaction(stream, statements, counts, 10000);
    }
    mssql.execute_transaction(stream, statements, 10000)
}

fn book(text id) -> result<db.Statement> {
    db.select_by(db.Dialect::SqlServer, "books", ["title"], "id", id)
}

fn lookup(db.Remote server, text password, text id) -> result<db.Table> {
    mssql.query_tls(server, password, book(id)?)
}

fn on_session(db.Remote server, text password, text id) -> result<db.Table> {
    let query = book(id)?;
    let stream = mssql.connect_tls(server, password)?;
    let answer = mssql.execute(stream, query, 10000);
    mssql.close(stream);
    answer
}

fn save_and_read(db.Remote server, text password, text id, text title)
        -> result<list<db.Table>> {
    let edit = db.update_by(db.Dialect::SqlServer, "books", ["title"], [some(title)], "id", id)?;
    mssql.transaction_tls(server, password, [edit, book(id)?])
}

fn main() -> result<unit> {
    let query = book("7")?;
    print(query.sql);
    ok(())
}
```

```text
SELECT [title] FROM [books] WHERE [id] = @p1
```

### `mssql.query_tls`

Connect, bind one statement, read its result and disconnect under the timeout
in [`db.remote`](db.md#choose-a-tls-endpoint). Send up to 128 nullable text parameters
named `@p1` through `@p128`. SQL text and each value have a limit of 4000 UTF-16
code units. Use explicit SQL casts for other parameter types.

### `mssql.connect_tls`

Open a reusable connection with SQL Server authentication. The driver asks for
full-session encryption during [PRELOGIN](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-tds/60f56408-0188-4cd5-8b90-25c6f2423868).
It verifies the certificate chain and name before sending [LOGIN7](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-tds/773a62b6-ee89-4c02-9e5e-344882630aac).
Provide a nonempty password and a server name of at most 128 UTF-16 units each.
The driver requires 4096-byte packets, one active request, and a successful login
to the requested database. It rejects redirection, login-only encryption and
version changes. Windows integrated authentication, federated login and strict
TDS 8.0 are outside this interface.

### `mssql.execute`

Use a connection from `mssql.connect_tls`. Wait for each result before starting
the next request, including through copies of the same handle. Pass a timeout
of 1 through 300000 milliseconds. A protocol failure or incomplete response
closes the connection. Use [`db.cell`](db.md) to distinguish SQL NULL from
a missing row or column. See [result types](#work-with-an-authenticated-tds-session) for conversion rules.

### `mssql.execute_transaction`

Run 1 to 128 statements together on an existing idle session. Pass a timeout in milliseconds for the whole batch. Leave transaction control to the driver and use the session exclusively. A successful commit leaves the connection open. Keep row counts enabled for guarded statements.

### `mssql.execute_checked_transaction`

Require an affected-row count before commit. Supply one `some(count)` or `none()` per statement, or an empty list to skip all checks. A mismatch or a failed exchange disconnects the session. A lost commit reply leaves the outcome uncertain.

### `mssql.close`

Close an idle connection and invalidate all its copies. The example stores the
result before closing so an error also reaches the cleanup path.

### `mssql.transaction_tls`

Run 1 through 128 statements on a new connection. Each RPC includes the
transaction descriptor returned by SQL Server. Use statements that support
transactions and leave transaction control to the driver. It checks every
response and the aggregate result budget before sending COMMIT. On an earlier
failure it disconnects to abandon the transaction. A lost COMMIT reply leaves
the outcome uncertain. Check the database before retrying.

## Read a page and continue

In an application, pass a configured service and use its next cursor. Here the example decodes an in-memory response and constructs a local client without connecting. Each network function in `browse` runs only when the application calls it.

```rustv
use std json;
use std mssql;

fn browse(mssql.Client service) -> result<mssql.Page> {
    let first = mssql.select_rows(service, "Books", ["id", "title"], 20, none())?;
    if let some(cursor) = first.after {
        return mssql.select_rows(service, "Books", ["id", "title"], 20, some(cursor));
    }
    mssql.get_row(service, "Books", "id", "7")
}

fn main() -> result<unit> {
    let service = mssql.client("http://127.0.0.1:5000/api", none(), 5000)?;
    let empty = mssql.Page([], none());
    let body = json.parse("{\"value\":[{\"id\":7}],\"nextLink\":\"?$after=more\"}")?;
    let page = mssql.page(body)?;
    if list_len(page.items) > list_len(empty.items) {
        print(option_unwrap_or(page.after, "last page"));
    }
    ok(())
}
```

```text
more
```

### `mssql.client`

Create a pool of up to four HTTP connections with a timeout of 1 through 300000 milliseconds. Pass a trusted HTTPS API root and optionally a bearer token. HTTP is accepted only without a token on `127.0.0.1`. Omit embedded credentials, queries and fragments. Choose the origin in trusted application configuration.

### `mssql.select_rows`

Read a page using `$first` from 1 through 1000. A nonempty list of up to 256 names supplies `$select`. Pass `after` from the previous page for `$after`. Only an opaque cursor is reused. The next request always targets the configured service.

### `mssql.get_row`

Read one entity by a single key name and value. Use an unreserved ASCII path segment of 1 through 256 bytes for the value. Dot segments are rejected. A non-success HTTP response, including a 404, returns an error.

### `mssql.Page`

Pair a list of JSON values with an optional continuation token. A successful empty HTTP response returns a page with no items or token.

### `mssql.page`

Decode a JSON object containing a `value` array with at most 65536 items. An optional `nextLink` must contain exactly one nonempty `$after` parameter. The decoder discards the origin and other parameters.

## Send changes and call a procedure

These functions take a configured service. The main program validates the object locally. It never modifies a database. The caller is responsible for checking authorization and the service's entity definitions.

```rustv
use std json;
use std mssql;

fn add(mssql.Client service, json.Value book) -> result<mssql.Page> {
    mssql.insert_row(service, "Books", book)
}

fn edit(mssql.Client service, text id, json.Value patch) -> result<mssql.Page> {
    mssql.update_row(service, "Books", "id", id, patch)
}

fn remove(mssql.Client service, text id) -> result<mssql.Page> {
    mssql.delete_row(service, "Books", "id", id)
}

fn find(mssql.Client service, json.Value params) -> result<mssql.Page> {
    mssql.procedure(service, "FindBooks", params)
}

fn main() -> result<unit> {
    let book = json.parse("{\"title\":\"Oak\"}")?;
    print(json.encode(book));
    ok(())
}
```

```text
{"title":"Oak"}
```

### `mssql.insert_row`

POST one JSON object to an exposed entity. Object bodies for inserts, updates and procedures must encode to at most 4 MiB. HTTP responses are capped at 16 MiB.

### `mssql.update_row`

PATCH named fields of an existing row with `If-Match: *`. A missing row should fail instead of being inserted. This header does not check a particular version.

### `mssql.delete_row`

DELETE at the path for a single key. Use the service's primary key name and an unreserved value. An HTTP 204 yields an empty page.

### `mssql.procedure`

POST an object of named parameters to a procedure exposed for [REST execution](https://learn.microsoft.com/en-us/azure/data-api-builder/concept/rest/stored-procedures). Use a procedure that returns a compatible response.

## Work with an authenticated TDS session

Use the binary helpers only when the application already manages protocol negotiation, authenticated transport and encryption. They do not open a connection. This example builds request packets and decodes an independent, synthetic DONE response.

```rustv
use std db;
use std mssql;

fn main() -> result<unit> {
    let query = db.statement("SELECT @p1", [some("Moss")])?;
    let packets = mssql.rpc(query, 4096)?;
    let done = hex"0401001500000100fd100000000200000000000000";
    let result_table = mssql.reply([done])?;
    print(int_text(list_len(packets)) + " packet");
    print(int_text(result_table.affected) + " affected");
    ok(())
}
```

```text
1 packet
2 affected
```

### `mssql.rpc`

Encode [TDS 7.4](https://learn.microsoft.com/en-us/openspecs/windows_protocols/ms-tds/619c43b6-9495-4a58-9e49-a4950db245b3) RPC packets for `sp_executesql` on an idle auto-commit session. Use its negotiated packet size from 512 through 32767. Bind at most 128 nullable `nvarchar(4000)` parameters named `@p1` onwards. Each value and the SQL text must fit 4000 UTF-16 code units.

### `mssql.reply`

Check packet order, session ID, lengths and final completion. Accept up to 16 MiB
in 32768 packets, 1024 columns, 65536 rows and 262144 cells in one result set.
Return nullable text values. Errors, unsupported types, incomplete data and
extra result sets fail.

| SQL Server type | Result |
| --- | --- |
| Integer, bit, finite real and float | Decimal text. Bits are `0` or `1`. |
| Decimal and numeric | Up to 38 significant digits with the declared scale, including trailing zeros. |
| Money and smallmoney | Exact signed decimal with four fractional digits. |
| Datetime and smalldatetime | Date and time separated by `T`. Datetime uses the nearest millisecond. Smalldatetime has whole minutes and displays zero seconds. |
| Date, time, datetime2 and datetimeoffset | ISO calendar date or clock with the declared fractional precision. A combined value uses `T`. The local offset is retained. |
| Uniqueidentifier | Lowercase hexadecimal groups separated by hyphens. |
| Binary and varbinary | Hexadecimal prefixed by `0x`. |
| Nchar and nvarchar | Strict Unicode, including surrogate pairs split across packets. |
| Char and varchar | Explicit UTF-8 or US English Windows-1252 with sort ID 0 or 52. Other collations require ASCII. |

`nvarchar(max)`, `varchar(max)` and `varbinary(max)` may contain up to 32768 chunks
per value within the same response budget. An empty value and SQL NULL remain
distinct. Cast other server types to a supported type in the query.
