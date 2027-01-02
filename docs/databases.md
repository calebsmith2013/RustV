# Connect to databases

Choose a driver by the service and transport available to your program. RustV supplies SQL builders, PostgreSQL, MySQL and SQL Server clients, and a separate REST client for Data API builder. A server or REST service runs separately. The [SQLite packages](sqlite.md) work with local files.

## Migrate a project database

Run `rustv db` at the project root, or add `--project DIRECTORY`. Start with a disposable SQLite file. Set `DB_ADAPTER=sqlite` in the project's [local settings](toolchain.md#configure-project-settings). The default file is `db/development.sqlite3`.

Commit the migration sources in `db/migrate/`. If `db/.gitignore` is missing, `rustv db new` creates it to exclude the generator lock, the default SQLite file and its journals. Commit this file too. Existing ignore files stay unchanged. If you already have a `db/.gitignore` or write migrations by hand, check that it covers `/.rustv-new.lock`, `/development.sqlite3` and `/development.sqlite3-*`. Add rules for any custom database paths.

```sh
rustv db new create_authors email:string:unique
rustv db new create_books title:string author_id:references:authors:index price:decimal:10:2:default=0
rustv db check --require-reversible
rustv db migrate --dry-run
rustv db migrate
rustv db status
```

Open the generated files in `db/migrate`. Each `VERSION_name.rv` supplies one `change()` function. The first file is equivalent to the following RustV code.

```rustv
use std db as s;

fn change() -> list<s.Change> {
    [
        s.table("authors", [s.string("email")]),
        s.unique_index("authors", ["email"])
    ]
}
```

`s.table` supplies the generated `id` and two insertion timestamps. Use `s.create_table` for an explicit column list. Fields are required unless you wrap a column in `s.nullable`. When adding a field to a populated table, make it nullable or give it a default. For example, `rustv db new add_profile_to_authors bio:long_text:nullable active:boolean:default=true` generates two additions. Without field arguments, `add_nickname_to_authors` generates a single nullable string.

The generator accepts `name:type` fields, optional `:nullable`, `:default=VALUE` and either `:index` or `:unique`. Use `string`, `varchar:SIZE`, `long_text`, `integer`, `bigint`, `decimal:PRECISION:SCALE`, `boolean`, `date`, `datetime`, `binary` or `references:TABLE`. String, integer, decimal and boolean defaults must fit the declared type. Edit the file directly for values containing a colon, multi-column indexes, renames and [other schema operations](api/db.md#define-a-table). A name outside the creation and addition patterns gives you an empty migration to fill in.

Use unique positive signed 64-bit versions and lower-case names such as `12_create_authors.rv`. The generator chooses a version after the latest local file. Commit the files in numeric order. Never edit an applied migration. Source checksums tolerate CRLF checkouts. For a change to an existing definition, add a new migration.

Keep at most 1,024 migration files in `db/migrate/`. Each file can contain up to 256 KiB of source, with a combined limit of 16 MiB. Offline `check` and `plan` apply the size limits to the files selected by `--only` or `--to`. Commands that read the database check the entire inventory.

### Review and apply changes

| Command | Effect |
| --- | --- |
| `rustv db check` | Evaluate each file once and validate all four SQL dialects. Add `--require-reversible` to reject missing inverses. |
| `rustv db plan --adapter postgres` | Print the local SQL. Use `--reverse` to see the undo operations. Both `check` and `plan` accept `--only VERSION` or `--to VERSION`. |
| `rustv db status --json` | Compare files with the database without compiling their bodies. A broken history returns a nonzero status, `consistent: false` and null values for `current_version` and `pending`. Version numbers are strings. |
| `rustv db version` | Print the last applied version, or `0` for an empty history. |
| `rustv db migrate --to VERSION` | Apply pending files through that version. Omit `--to` to apply all pending files. |
| `rustv db rollback` | Undo the last file. Use `--steps N` to undo several, or `--to VERSION` to keep that version and undo later ones. `--to 0` undoes everything. |

`check` and `plan --adapter NAME` need no database or `.env`. They validate known definitions in the selected range. They cannot check existing rows, external tables, server-specific limits or permissions. Migrations run as trusted project code, even for a preview. Keep `change()` deterministic and free of side effects.

Use `--dry-run` with `migrate` or `rollback` to read actual history and preview the selected SQL. To apply that review, repeat the command with `--expect-plan HASH` in place of `--dry-run`, using the 64 hexadecimal digits after `-- plan-sha256`. This checks the dialect, direction, history, selected sources, SQL and rollback checksums. Verify the destination separately. The digest excludes connection settings and application data.

Both write commands support `--from VERSION`. This requires that exact current version and compiles only files in the requested range. If a pending file cannot compile, read `rustv db version` and use `rustv db rollback --from VERSION` to undo an earlier change. Every applied source is still checked. A rollback also requires the SQL inverse to match the saved checksum. Recreating a dropped table or column cannot restore its data. Keep a verified backup.

### Select the migration backend

Process variables override project `.env` values. Keep credentials and private keys outside version control. The full SDK supplies the server drivers. Run `rustv capabilities` to check the installed kit.

| `DB_ADAPTER` | Settings and commit behavior |
| --- | --- |
| `sqlite` | `DB_NAME` sets the file path. Existing files need a matching nonzero `DB_APPLICATION_ID` (default `0x5256534d`, supplied as a decimal integer). The file generation advances on every committed file, including rollback. |
| `postgres`, `mssql` | Use an existing database. Each file and its history row commit in a single transaction. |
| `mysql`, `mariadb` | Use an existing database with autocommit and foreign key checks enabled. Schema statements can commit individually. |

For an existing SQLite application, check its `application_id` and `user_version` before adopting migrations. Migration history starts at version zero. The file generation continues from its current `user_version`. If it starts at 42, applying a first migration named `2_create_authors.rv` advances it to 43. Rolling that migration back advances it to 44. Pass the expected file generation to [`sqlite_store.apply`](api/sqlite_store.md), even after a rollback.

Server settings are `DB_HOST`, `DB_NAME`, `DB_USER` and `DB_PASSWORD`. Optional `DB_PORT` defaults to `5432`, `1433` or `3306` as appropriate. `DB_TIMEOUT_MS` defaults to `30000`. TLS verification uses the SDK trust roots or a DER certificate in `DB_CA_FILE`. PostgreSQL, MySQL and MariaDB also accept `DB_CLIENT_CERT_FILE`, `DB_CLIENT_KEY_FILE` and a comma-separated `DB_CLIENT_CHAIN_FILES` list of intermediate DER files. Only trusted PostgreSQL and MySQL-compatible services on `127.0.0.1` can opt into `DB_TLS=off`.

### Handle concurrent runs and failures

Server migrations take a session lock before reading history. A competing writer fails immediately if another runner holds the lock. SQLite checks the file generation inside each write transaction and refuses to replace an existing file when creating a new database. After a conflict, wait for the other runner to finish and check `rustv db status` before making a new plan.

The runner reserves `rustv_schema_migrations` for its history. A failure can leave earlier files applied. Check `rustv db status` before retrying, especially after a lost connection. On MySQL and MariaDB, `applying 2/3` means statement two was about to run or may have committed. Compare `rustv db plan --only VERSION --adapter mysql` with the actual schema. Include `--reverse` for `reverting`. Reconcile the schema and history before proceeding. The runner refuses automatic replay of an incomplete migration.

## Choose a connection

Use the full SDK or the [Linux service SDK](toolchain.md#build-a-linux-service-sdk)
for PostgreSQL, MySQL, MariaDB and SQL Server. The standalone command kit
can prepare statements and use SQLite locally.

| Use case | Import | Requirements |
| --- | --- | --- |
| Build SQL, bind text and read results | [`use std db;`](api/db.md) | No connection needed. |
| PostgreSQL over TLS or trusted loopback | [`use std postgres;`](api/postgres.md) | Protocol 3.0, UTF-8, SCRAM-SHA-256 or explicitly configured passwordless access. |
| MySQL or MariaDB over TLS or trusted loopback | [`use std mysql;`](api/mysql.md) | Protocol 4.1, prepared statements, a supported plugin and a compatible server authentication state. |
| SQL Server over verified TLS | [`use std mssql;`](api/mssql.md#query-sql-server-directly) | SQL Server authentication, TDS 7.4 and a server certificate valid for your endpoint. |
| SQL Server or Azure SQL through REST | [`use std mssql;`](api/mssql.md) | A configured Data API builder service. Use HTTPS for bearer credentials. |
| TDS 7.4 requests and replies | [`use std mssql;`](api/mssql.md#work-with-an-authenticated-tds-session) | An application-owned, authenticated session with its own transport. |
| SQLite reads, writes and [schema upgrades](api/sqlite_store.md#upgrade-a-database-in-steps) | [`use sdk sqlite;`](api/sqlite.md), [`use sdk sqlite_store;`](api/sqlite_store.md) | An installed SDK package and a file path. Follow the package's value format. |

Use verified TLS whenever possible. The PostgreSQL and MySQL `connect`, `query` and `transaction` calls use unencrypted TCP on `127.0.0.1`. Reserve these for a trusted local service on a host where other processes cannot impersonate that endpoint. A local address alone does not authenticate the server.

The MySQL driver supports `caching_sha2_password` and the legacy `mysql_native_password` plugin. A cache miss with `caching_sha2_password` can require full authentication. RustV sends the password for this exchange only inside a verified TLS session. The unencrypted path refuses the request.

## Connect with verified TLS

Choose the expected DNS name or IP address from trusted project configuration. The driver uses that same name to connect and to verify the server certificate. Keep the password in the project [`.env`](toolchain.md#configure-project-settings). Never accept the destination or the trust anchor from a submitted form.

1. Construct [`db.remote`](api/db.md#choose-a-tls-endpoint) with the address, port, user, database, timeout and trust policy. Use `none()` for the SDK's bundled roots. For an internal service, pass `some(ca)` with a single DER-encoded CA certificate. This replaces the root list for that connection. Keep the certificate separate from its private key.
2. Call [`postgres.query_tls`](api/postgres.md#verify-the-server), [`mysql.query_tls`](api/mysql.md#verify-the-server) or [`mssql.query_tls`](api/mssql.md#query-sql-server-directly) for one bound statement. Choose `transaction_tls` for a group or `connect_tls` when you need to keep session state.
3. Treat a refused upgrade, expired certificate, name mismatch or untrusted issuer as a connection failure. Check the configured endpoint, certificate chain and clock. The driver never retries a TLS request over plaintext.

A PostgreSQL server must accept the protocol's SSLRequest. A MySQL server must advertise SSL support and accept the selected login plugin. A SQL Server must accept full-session encryption, a verified TLS handshake and SQL logins. The initial protocol negotiation is visible on the network. RustV waits for certificate verification before sending the database login. The connection timeout covers negotiation and authentication. All three drivers require server verification for remote connections.

## Authenticate with a client certificate

[PostgreSQL](api/postgres.md#present-a-client-certificate) and
[MySQL or MariaDB](api/mysql.md#present-a-client-certificate) can also
present a client certificate. SQL Server currently uses server
authentication and a SQL login.

1. Require client authentication on the server. For example, configure
   PostgreSQL with a matching client identity and `clientcert=verify-full`
   on the intended `hostssl` rule, or set `REQUIRE X509` on the MySQL
   account. Keep the usual database login and permissions in place.
2. Build the `db.Remote` endpoint as above. Read the DER client chain and
   matching private key from access-controlled files outside the repository.
   Call [`net.client_tls(peer.hostname, peer.authority, chain, key)`](api/net.md#require-client-certificates).
   The authority here verifies the **server**. The database server holds
   the CA that verifies the **client**.
3. Pass the identity between the endpoint and password in `connect_mtls`,
   `query_mtls` or `transaction_mtls`. A hostname or trust policy mismatch
   fails before DNS lookup. The binding does not restrict the port.
4. To rotate the client certificate, load a new handle and open a fresh
   session. Existing sessions keep their original authentication. Keep
   the old key out of logs and remove it when the transition is complete.

Use the [disposable database checks](../tests/stages/database/README.md#verify-client-certificates)
to confirm that the service requires a trusted client certificate.

## Configure a local project

In the directory of a [RustV project](toolchain.md#configure-project-settings), run `rustv env`. Add the keys below and fill in the values locally. Use a dedicated database account with only the required privileges. Keep the actual `.env` file out of version control and deployment bundles. Share only an empty template.

```text
DB_PORT=
DB_NAME=
DB_USER=
DB_PASSWORD=
```

Choose port 5432 for a default PostgreSQL installation or 3306 for MySQL. Use the actual listener port if it differs. This program reads only a file you pass on the command line. It binds a parameter even though the query needs no application table.

```rustv
use std db;
use std dotenv;
use std postgres;

fn main() -> result<unit> {
    let file = option_ok_or(list_first(args()), "supply the local settings path")?;
    let settings = dotenv.load(file)?;
    let port = parse_int(option_ok_or(map_get(settings, "DB_PORT"), "missing port")?)?;
    let user = option_ok_or(map_get(settings, "DB_USER"), "missing user")?;
    let name = option_ok_or(map_get(settings, "DB_NAME"), "missing database")?;
    let password = option_ok_or(map_get(settings, "DB_PASSWORD"), "missing password")?;
    let server = db.local(port, user, name, 30000)?;
    let cmd = db.statement("SELECT $1::text AS greeting", [some("Hello")])?;
    let table = postgres.query(server, password, cmd)?;
    print(option_unwrap_or(db.cell(table, 0, "greeting")?, "NULL"));
    ok(())
}
```

Save the example as `main.rv`. Run `rustv run main.rv -- .env`. A configured PostgreSQL service returns `Hello`. For MySQL, use the [MySQL query example](api/mysql.md#query-a-local-service). Keep passwords out of process arguments, logs, public HTTP responses and generated client code.

## Build a query from application input

Keep identifiers and operations under application control. For example, map a sort option to a small list of permitted columns. Check authorization independently from syntax. Parameter binding protects values in a fixed query. It cannot decide which records a user may access.

```rustv
use std db;

fn find_book(text supplied_id) -> result<db.Statement> {
    db.select_by(db.Dialect::Postgres, "books", ["title", "author"], "id", supplied_id)
}

fn main() -> result<unit> {
    let query = find_book("42")?;
    print(query.sql);
    ok(())
}
```

The result is `SELECT "title", "author" FROM "books" WHERE "id" = $1` with one separate value. Use `db.cell` to distinguish a missing row from SQL null. In an HTTP handler, check for an empty table before reading a cell. Choose a response such as 404 for a missing resource. Avoid exposing server errors or a complete database row by default.

## Set limits and handle failures

- Use `query` for one request or serialize access to a reused connection. Close the handle on every path. Reconnect after an exchange error.
- Bound results in SQL. One PostgreSQL, MySQL or SQL Server exchange accepts up to 16 MiB of response frames, 1024 columns, 65536 rows and 262144 cells. These wire limits do not specify the memory size of the decoded table.
- A transaction accepts up to 128 commands with one shared deadline and an additional aggregate result budget. Use transactional statements and storage. Some database operations commit implicitly. A failed connection while committing can leave the outcome unknown. Confirm the outcome before retrying.
- Bind plain text or null. Explicit casts help the server resolve types. Use SQL conversion functions for other encodings. In the MySQL binary protocol, select arbitrary binary columns as `HEX(column)` when their contents may be invalid UTF-8.
- For SQL Server, choose `mssql.query_tls` for a native SQL login. For a Data API builder deployment, configure the service to expose only the necessary entities and operations and pass a trusted service root to `mssql.client`. The standalone `mssql.rpc` encoder is for callers managing their own TDS connection.
