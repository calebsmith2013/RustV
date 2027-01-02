# Use MySQL prepared statements

Use `std mysql` over verified TLS or with a trusted MySQL or MariaDB service on IPv4 loopback. Parameters are text or null. The server prepares each statement and returns binary rows. Check [authentication and transport limits](../databases.md#choose-a-connection) before choosing this driver.

## Verify the server

Use the name on the certificate as the connection target. For a private CA, pass a DER root to [`db.remote`](db.md#choose-a-tls-endpoint). The example builds the command offline. The `lookup` function takes a password from the caller so it can stay in the project's [local configuration](../databases.md#configure-a-local-project).

```rustv
use std db;
use std mysql;

fn batch(db.Remote peer, text password, list<db.Statement> commands) -> result<list<db.Table>> {
    mysql.transaction_tls(peer, password, commands)
}

fn session(db.Remote peer, text password, db.Statement cmd) -> result<db.Table> {
    let stream = mysql.connect_tls(peer, password)?;
    let table = mysql.execute(stream, cmd, peer.config.timeout_ms);
    mysql.close(stream);
    table
}

fn lookup(db.Remote peer, text password, db.Statement cmd) -> result<db.Table> {
    mysql.query_tls(peer, password, cmd)
}

fn main() -> result<unit> {
    let peer = db.remote("sql.example.org", 3306, "reader", "catalog", 30000, none())?;
    let cmd = db.statement("SELECT ? AS label", [some("Oak")])?;
    print(peer.hostname);
    print(cmd.sql);
    ok(())
}
```

```text
sql.example.org
SELECT ? AS label
```

### `mysql.connect_tls`

Read the server greeting and require the SSL capability. Send the [SSLRequest packet](https://dev.mysql.com/doc/dev/mysql-server/latest/page_protocol_connection_phase_packets_protocol_ssl_request.html), verify the certificate and then send the login. With `caching_sha2_password` a server may [request full authentication](https://dev.mysql.com/doc/dev/mysql-server/latest/page_caching_sha2_authentication_exchanges.html). The client sends a NUL-terminated password only through this verified channel. Plugin switches remain unavailable. Use [`mysql.connect_mtls`](#present-a-client-certificate) to supply a client certificate. On success, use `mysql.execute` and `mysql.close` as with a local connection.

### `mysql.query_tls`

Run one bound statement on a fresh verified MySQL session and close it. The deadline includes connection setup, TLS, authentication and the query. A failed TLS request never falls back to an unencrypted connection.

### `mysql.transaction_tls`

Run 1 to 128 statements on a new verified connection within a single deadline. The driver returns the result tables in order. As with `mysql.transaction`, check the outcome before retrying if the connection was lost during commit.

## Present a client certificate

Use a [client identity](net.md#require-client-certificates) when the
server requires a certificate in addition to the login. Configure that
requirement on the server. This example prepares a bound statement
offline. Its helpers accept an identity from the caller so the same
configuration can serve several independent sessions.

```rustv
use std db;
use std net;
use std mysql;

fn identity(db.Remote peer, bytes leaf, bytes key) -> result<net.ClientTls> {
    net.client_tls(peer.hostname, peer.authority, [leaf], key)
}

fn read_one(db.Remote peer, net.ClientTls client, text password, db.Statement cmd) -> result<db.Table> {
    mysql.query_mtls(peer, client, password, cmd)
}

fn read_pair(db.Remote peer, net.ClientTls client, text password,
             list<db.Statement> commands) -> result<list<db.Table>> {
    mysql.transaction_mtls(peer, client, password, commands)
}

fn session(db.Remote peer, net.ClientTls client, text password, db.Statement cmd) -> result<db.Table> {
    let stream = mysql.connect_mtls(peer, client, password)?;
    defer mysql.close(stream);
    mysql.execute(stream, cmd, peer.config.timeout_ms)
}

fn main() -> result<unit> {
    let peer = db.remote("sql.example.org", 3306, "reader", "catalog", 30000, none())?;
    let cmd = db.statement("SELECT ? AS label", [some("Birch")])?;
    print(peer.hostname);
    print(cmd.sql);
    ok(())
}
```

```text
sql.example.org
SELECT ? AS label
```

### `mysql.connect_mtls`

Connect as with `mysql.connect_tls` and offer the client certificate
during TLS negotiation. A different hostname or server trust policy
fails before the connection opens. Login and database permissions still
apply. Close the resulting session with `mysql.close`.

### `mysql.query_mtls`

Run one bound statement and close the session. The same deadline covers
connection, handshake, authentication and execution. A failed handshake
stops the operation without a retry.

### `mysql.transaction_mtls`

Run 1 to 128 statements in order on a fresh session using the client
identity. As with `mysql.transaction_tls`, a lost connection during
commit can leave the outcome unknown. Check the server before retrying.

## Query a local service

Use a question mark for each value. With no arguments, the example prints the template. Pass a [configuration file](../databases.md#configure-a-local-project) to run the query against your database.

```rustv
use std db;
use std dotenv;
use std mysql;

fn main() -> result<unit> {
    let cmd = db.statement("SELECT ? AS label", [some("Oak")])?;
    let some(file) = list_first(args()) else { print(cmd.sql); return ok(()); };
    let config = dotenv.load(file)?;
    let user = option_ok_or(map_get(config, "DB_USER"), "missing user")?;
    let name = option_ok_or(map_get(config, "DB_NAME"), "missing database")?;
    let password = option_ok_or(map_get(config, "DB_PASSWORD"), "missing password")?;
    let port = parse_int(option_unwrap_or(map_get(config, "DB_PORT"), "3306"))?;
    let server = db.local(port, user, name, 30000)?;
    let row = mysql.query(server, password, cmd)?;
    print(option_unwrap_or(db.scalar(row)?, "NULL"));
    ok(())
}
```

```text
SELECT ? AS label
```

### `mysql.query`

Open a connection, prepare and execute one statement, read the result and close the connection. The server's parameter count must agree with the supplied list. The timeout covers login and I/O together.

## Manage sessions and transactions

Use a single connection for session state. Use a transaction for a bounded group of transactional statements. This example constructs a command locally and defines both access patterns for use in an application.

```rustv
use std db;
use std mysql;
use std net;

fn batch(net.Connection stream, list<db.Statement> statements, bool require_one)
        -> result<list<db.Table>> {
    if require_one {
        let counts = [some(1); list_len(statements)];
        return mysql.execute_checked_transaction(stream, statements, counts, 10000);
    }
    mysql.execute_transaction(stream, statements, 10000)
}

fn run(db.Config server, text password, db.Statement cmd) -> result<db.Table> {
    let conn = mysql.connect(server, password)?;
    let result_table = mysql.execute(conn, cmd, 5000);
    mysql.close(conn);
    result_table
}

fn together(db.Config server, text password, db.Statement cmd) -> result<list<db.Table>> {
    let count = db.statement("SELECT COUNT(*) FROM books", [])?;
    mysql.transaction(server, password, [cmd, count])
}

fn main() -> result<unit> {
    let cmd = db.select_by(db.Dialect::MySql, "books", ["title"], "id", "7")?;
    print(cmd.sql);
    ok(())
}
```

```text
SELECT `title` FROM `books` WHERE `id` = ?
```

### `mysql.connect`

Negotiate MySQL protocol 4.1 on loopback. Supported plugins are `caching_sha2_password` with fast authentication and the legacy `mysql_native_password` used by some MariaDB installations. Full password exchange, plugin switches, compression, local file upload and multiple statements are unavailable. A cache miss can require full authentication. Use `mysql.connect_tls` when the server may require it.

### `mysql.execute`

Prepare and bind one command on an idle connection. Close the prepared statement after the result. Serialize access to the connection. A failed exchange closes the socket. Server errors return a numeric code without the diagnostic text.

### `mysql.execute_transaction`

Run 1 to 128 statements together on an existing idle session. Pass a timeout in milliseconds for the whole batch. Leave transaction control to the driver and use the session exclusively. A successful commit leaves the connection open. Use transactional tables and avoid DDL or any other statement that commits implicitly. If the server reports that the transaction ended, the driver stops the batch immediately. It cannot undo a statement that already committed.

### `mysql.execute_checked_transaction`

Require an affected-row count before commit. Supply one `some(count)` or `none()` per statement, or an empty list to skip all checks. A mismatch or a failed exchange disconnects the session. A lost commit reply leaves the outcome uncertain.

### `mysql.close`

Release the TCP connection and invalidate its aliases. Save the result of `execute` before propagating errors so the cleanup always runs.

### `mysql.transaction`

Execute 1 to 128 statements between `START TRANSACTION` and `COMMIT` on a fresh session. The driver sends only those two fixed control messages with [COM_QUERY](https://dev.mysql.com/doc/dev/mysql-server/latest/page_protocol_com_query.html). MySQL 8.4 rejects a prepared `START TRANSACTION`. Application statements use the prepared protocol even when the parameter list is empty. Return the tables in request order. Choose a transactional storage engine and exclude statements that cause implicit commits. Failure closes the connection. Check the outcome before retrying a lost commit reply.

## Encode a request and decode a row

The two request encoders include the packet header. The decoders expect the payload of a single packet. Here the server has assigned statement ID 7. The synthetic metadata describes an unsigned 32-bit integer.

```rustv
use std bytes;
use std db;
use std mysql;

fn main() -> result<unit> {
    let cmd = db.statement("SELECT ?", [some("42")])?;
    let prepare = mysql.prepare_packet(cmd)?;
    let bind = mysql.execute_packet(7, cmd.values)?;
    if bytes.index(prepare, 4) != 22 || bytes.index(bind, 4) != 23 {
        return err("unexpected command");
    }
    let meta = hex"036465660000000176000c2d000b000000032000000000";
    let field = mysql.column(meta)?;
    if field != mysql.Column("v", 3, true) { return err("unexpected metadata"); }
    let row = mysql.data_row(hex"00002a000000", [field])?;
    print(field.name + " = " + option_unwrap_or(row[0], "NULL"));
    ok(())
}
```

```text
v = 42
```

### `mysql.prepare_packet`

Build a sequence-zero `COM_STMT_PREPARE` packet containing only the SQL. Parameter values remain separate.

### `mysql.execute_packet`

Build a [COM_STMT_EXECUTE packet](https://dev.mysql.com/doc/dev/mysql-server/latest/page_protocol_com_stmt_execute.html) with a 32-bit statement ID, a null bitmap, parameter types and length-prefixed data. Treat this packet as sensitive.

### `mysql.Column`

Construct the label, wire type ID and unsigned flag required by the binary row reader. Use matching server metadata for each real result set.

### `mysql.column`

Decode a protocol 4.1 column definition, choosing the displayed label over the original field name. Reject malformed length fields and truncated or trailing metadata.

### `mysql.data_row`

Decode one binary row according to its column vector. Return integers, finite floating-point values, decimal strings, date and time values, bit fields as hexadecimal, UTF-8 strings and nulls. Use `HEX(column)` in SQL for arbitrary binary data. Invalid UTF-8, unsupported non-null values and extra bytes fail.
