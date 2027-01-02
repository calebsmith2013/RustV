# Query PostgreSQL

Use `std postgres` over verified TLS or with a trusted PostgreSQL service on IPv4 loopback. The driver uses the [extended query protocol](https://www.postgresql.org/docs/current/protocol-flow.html) and UTF-8 text. Read the [connection limits](../databases.md#choose-a-connection) before deploying.

## Verify the server

Use the name on the certificate as the connection target. For a private CA, pass a DER root to [`db.remote`](db.md#choose-a-tls-endpoint). The example builds the command offline. The `lookup` function takes a password from the caller so it can stay in the project's [local configuration](../databases.md#configure-a-local-project).

```rustv
use std db;
use std postgres;

fn batch(db.Remote peer, text password, list<db.Statement> commands) -> result<list<db.Table>> {
    postgres.transaction_tls(peer, password, commands)
}

fn session(db.Remote peer, text password, db.Statement cmd) -> result<db.Table> {
    let stream = postgres.connect_tls(peer, password)?;
    let table = postgres.execute(stream, cmd, peer.config.timeout_ms);
    postgres.close(stream);
    table
}

fn lookup(db.Remote peer, text password, db.Statement cmd) -> result<db.Table> {
    postgres.query_tls(peer, password, cmd)
}

fn main() -> result<unit> {
    let peer = db.remote("sql.example.org", 5432, "reader", "catalog", 30000, none())?;
    let cmd = db.statement("SELECT $1::text AS label", [some("Oak")])?;
    print(peer.hostname);
    print(cmd.sql);
    ok(())
}
```

```text
sql.example.org
SELECT $1::text AS label
```

### `postgres.connect_tls`

Request TLS with the [PostgreSQL SSLRequest message](https://www.postgresql.org/docs/current/protocol-message-formats.html). Only a single `S` response starts the handshake. RustV sends the startup message after verification. The SCRAM-SHA-256 rules below still apply. SCRAM-SHA-256-PLUS remains unavailable. Use [`postgres.connect_mtls`](#present-a-client-certificate) to supply a client certificate. On success, use `postgres.execute` and `postgres.close` as with a local connection.

### `postgres.query_tls`

Run one bound statement on a fresh verified PostgreSQL session and close it. The deadline includes connection setup, TLS, authentication and the query. A failed TLS request never falls back to an unencrypted connection.

### `postgres.transaction_tls`

Run 1 to 128 statements on a new verified connection within a single deadline. The driver returns the result tables in order. As with `postgres.transaction`, check the outcome before retrying if the connection was lost during commit.

## Present a client certificate

Use a [client identity](net.md#require-client-certificates) when the
server requires a certificate in addition to the login. Configure that
requirement on the server. This example prepares a bound statement
offline. Its helpers accept an identity from the caller so the same
configuration can serve several independent sessions.

```rustv
use std db;
use std net;
use std postgres;

fn identity(db.Remote peer, bytes leaf, bytes key) -> result<net.ClientTls> {
    net.client_tls(peer.hostname, peer.authority, [leaf], key)
}

fn read_one(db.Remote peer, net.ClientTls client, text password, db.Statement cmd) -> result<db.Table> {
    postgres.query_mtls(peer, client, password, cmd)
}

fn read_pair(db.Remote peer, net.ClientTls client, text password,
             list<db.Statement> commands) -> result<list<db.Table>> {
    postgres.transaction_mtls(peer, client, password, commands)
}

fn session(db.Remote peer, net.ClientTls client, text password, db.Statement cmd) -> result<db.Table> {
    let stream = postgres.connect_mtls(peer, client, password)?;
    defer postgres.close(stream);
    postgres.execute(stream, cmd, peer.config.timeout_ms)
}

fn main() -> result<unit> {
    let peer = db.remote("sql.example.org", 5432, "reader", "catalog", 30000, none())?;
    let cmd = db.statement("SELECT $1::text AS label", [some("Birch")])?;
    print(peer.hostname);
    print(cmd.sql);
    ok(())
}
```

```text
sql.example.org
SELECT $1::text AS label
```

### `postgres.connect_mtls`

Connect as with `postgres.connect_tls` and offer the client certificate
during TLS negotiation. A different hostname or server trust policy
fails before the connection opens. Login and database permissions still
apply. Close the resulting session with `postgres.close`.

### `postgres.query_mtls`

Run one bound statement and close the session. The same deadline covers
connection, handshake, authentication and execution. A failed handshake
stops the operation without a retry.

### `postgres.transaction_mtls`

Run 1 to 128 statements in order on a fresh session using the client
identity. As with `postgres.transaction_tls`, a lost connection during
commit can leave the outcome unknown. Check the server before retrying.

## Read one value

With no arguments, print the SQL without making a connection. Pass a [settings file](../databases.md#configure-a-local-project) to read a constant back from a running server. The server resolves parameter types, so use a cast when a parameter has no other type context.

```rustv
use std db;
use std dotenv;
use std postgres;

fn main() -> result<unit> {
    let cmd = db.statement("SELECT $1::text AS title", [some("Blue")])?;
    let some(file) = list_first(args()) else { print(cmd.sql); return ok(()); };
    let config = dotenv.load(file)?;
    let user = option_ok_or(map_get(config, "DB_USER"), "missing user")?;
    let name = option_ok_or(map_get(config, "DB_NAME"), "missing database")?;
    let password = option_ok_or(map_get(config, "DB_PASSWORD"), "missing password")?;
    let port = parse_int(option_unwrap_or(map_get(config, "DB_PORT"), "5432"))?;
    let server = db.local(port, user, name, 30000)?;
    let row = postgres.query(server, password, cmd)?;
    print(option_unwrap_or(db.scalar(row)?, "NULL"));
    ok(())
}
```

```text
SELECT $1::text AS title
```

### `postgres.query`

Connect, run a single parameterized statement and close the connection, including on error. One timeout covers startup and I/O. Queries return column labels and nullable text. The final number in a command tag supplies the count where available.

## Reuse a session or group statements

The two functions illustrate different lifetimes. A session allows separate requests and a fresh transaction commits a complete group. The example prints the command without connecting.

```rustv
use std db;
use std postgres;
use std net;

fn batch(net.Connection stream, list<db.Statement> statements, bool require_one)
        -> result<list<db.Table>> {
    if require_one {
        let counts = [some(1); list_len(statements)];
        return postgres.execute_checked_transaction(stream, statements, counts, 10000);
    }
    postgres.execute_transaction(stream, statements, 10000)
}

fn one_session(db.Config server, text password, db.Statement cmd) -> result<db.Table> {
    let conn = postgres.connect(server, password)?;
    let answer = postgres.execute(conn, cmd, 5000);
    postgres.close(conn);
    answer
}

fn both(db.Config server, text password, db.Statement cmd) -> result<list<db.Table>> {
    let clock = db.statement("SELECT CURRENT_DATE", [])?;
    postgres.transaction(server, password, [clock, cmd])
}

fn main() -> result<unit> {
    let cmd = db.select_by(db.Dialect::Postgres, "books", ["title"], "id", "7")?;
    print(cmd.sql);
    ok(())
}
```

```text
SELECT "title" FROM "books" WHERE "id" = $1
```

### `postgres.connect`

Open protocol 3.0 on loopback. A nonempty password requires [SCRAM-SHA-256](https://www.postgresql.org/docs/current/sasl-authentication.html) with a verified server signature. The implementation accepts printable ASCII passwords, 8 to 128 salt bytes and 4096 to 65536 iterations. An empty password opts into a server configured to allow passwordless access. Cleartext and MD5 password requests fail.

### `postgres.execute`

Send a statement on an idle connection, with a timeout in milliseconds for this exchange. Serialize access to the connection. A failed protocol exchange closes the shared socket. A server error exposes the SQLSTATE when available.

### `postgres.execute_transaction`

Run 1 to 128 statements together on an existing idle session. Pass a timeout in milliseconds for the whole batch. Leave transaction control to the driver and use the session exclusively. A successful commit leaves the connection open. The driver verifies the server's transaction state and the begin and commit tags.

### `postgres.execute_checked_transaction`

Require an affected-row count before commit. Supply one `some(count)` or `none()` per statement, or an empty list to skip all checks. A mismatch or a failed exchange disconnects the session. A lost commit reply leaves the outcome uncertain.

### `postgres.close`

Close the underlying TCP connection, including its aliases. Save the result before calling `close` so an early `?` cannot skip cleanup.

### `postgres.transaction`

Run 1 to 128 statements between `BEGIN` and `COMMIT` on one fresh session. The returned tables follow the input order. A failing statement stops the group and closes the connection. Omit transaction control from the inputs. Losing the final reply leaves the commit outcome uncertain.

## Inspect protocol messages

The request encoder emits complete frontend messages. The two decoders take just the payload of one backend message, without its type or length.

```rustv
use std db;
use std bytes;
use std postgres;

fn main() -> result<unit> {
    let cmd = db.statement("SELECT $1::text AS v", [some("7")])?;
    let packet = postgres.request(cmd)?;
    if !bytes.starts_with(packet, b"P") { return err("expected Parse"); }
    let names = postgres.columns(hex"0001760000000000000000000019ffffffffffff0000")?;
    let row = postgres.data_row(hex"00010000000137", list_len(names))?;
    print(names[0] + " = " + option_unwrap_or(row[0], "NULL"));
    ok(())
}
```

```text
v = 7
```

### `postgres.request`

Encode Parse, Bind, Describe, Execute and Sync for an unnamed statement and portal. Values use the text format. The bytes can contain sensitive parameter data.

### `postgres.columns`

Read the labels from a RowDescription body. Reject binary formats, malformed metadata, more than 1024 fields or trailing bytes.

### `postgres.data_row`

Decode an exact-width DataRow body. Negative-one lengths represent null, zero means empty text and other lengths must fit in the payload. Require valid UTF-8 and no trailing bytes.
