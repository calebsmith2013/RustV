# Database checks

## Test project migrations

Run `make check-database-migrations` with the full SDK build. This also runs during `make check-bootstrap`. [The CLI fixture](migrations.py) uses a temporary project in `build/` and strips inherited `DB_*` variables. It generates native migrations, checks source limits and the four dialects offline, then runs `rustv db migrate` and `rustv db rollback` against SQLite.

Two writers try to apply the same reviewed plan to an empty database. Exactly one must succeed. An independent connection checks the data, journal and generation after successful and failed changes. A second database verifies that the runner checks application ownership and preserves existing records. Run `make check-standalone-sdk` to check offline planning and SQLite migrations in a relocated kit.

For a live adapter, use a fresh test project and an **empty disposable database**. Set the [migration connection settings](../../../docs/databases.md#select-the-migration-backend) in its `.env` and clear any exported `DB_*` overrides. The test account needs permission to create, alter and drop tables and indexes, add foreign keys, and read and write migration history. Run the following at the test project root.

```sh
rustv db new create_authors name:string:unique
rustv db new create_books author_id:references:authors:index price:decimal:12:2:default=-2.50
rustv db migrate --from 0 --dry-run
rustv db migrate --from 0
rustv db new add_profile_to_books favorite:boolean:default=true editor_id:references:authors:nullable:index
rustv db migrate
rustv db status --json
rustv db rollback
rustv db rollback --to 0
```

After the first apply, insert an author and a book using that author's ID in an independent client. Confirm the price and foreign key, then check that the row survives the additions and the first rollback. At the end, only the empty `rustv_schema_migrations` table should remain. Dispose of the database after the test.

## Test server connections

The three server fixtures also commit transactions on an existing connection and deliberately fail an affected-row check. The client must close the failed session. The SQL Server fixture checks the rollback from a new connection. The MySQL fixture alters a session-local temporary table inside a transaction and checks that the client stops on the implicit commit. The fixtures use `DB_TIMEOUT_MS` from the test settings for opening sessions and single-use requests. The default is 30000 milliseconds.

These programs exercise the installed standard modules against a **disposable local database**. Ordinary [contracts](../../contracts/stdlib/) need no configured server. The live tests create temporary tables named `notes`, read and update them within the same session and exercise a rejected request.

1. Use a disposable PostgreSQL, MySQL or MariaDB instance bound only to the trusted local machine. Use a dedicated account that can create temporary tables. For MySQL-compatible servers, use transactional InnoDB storage.
2. Put the connection settings in an ignored `.env` file for a separate test project. See [Connect to databases](../../../docs/databases.md) for the four keys and the authentication requirements. Pass only the path to the program.
3. From the RustV repository, choose the corresponding test. The programs do not read default credentials or select a default database.

```sh
build/rustv2 run tests/stages/database/pg_live.rv -- "$TEST_PROJECT/.env"
build/rustv2 run tests/stages/database/mysql_live.rv -- "$TEST_PROJECT/.env"
```

[pg_live.rv](pg_live.rv) checks authentication, result metadata, nulls, quotes, non-ASCII values, connection reuse and transaction execution. [mysql_live.rv](mysql_live.rv) also verifies signed and unsigned integers, decimal text and a leap-day date. Each program verifies a fresh connection after an intentional error. Keep the test project and server logs outside distributed artifacts.

## Verify TLS on loopback

Use a temporary CA and configure the disposable server with a certificate for `localhost` only. The certificate must exclude `127.0.0.1`. Keep the issuer out of the public root list and pass its public DER certificate as the second argument. Keep both private keys outside the project. Use a SCRAM account for PostgreSQL and a supported login plugin for MySQL.

```sh
build/rustv2 run tests/stages/database/pg_live.rv -- "$TEST_PROJECT/.env" "$TEST_PROJECT/ca.der"
build/rustv2 run tests/stages/database/mysql_live.rv -- "$TEST_PROJECT/.env" "$TEST_PROJECT/ca.der"
```

Both checks require rejection of the IP address with that CA and rejection of the DNS name with only the bundled roots. They then connect to `localhost` with the CA and read the server session status to confirm encryption. The same CRUD, transaction and error checks run over TLS.

For MySQL 8.4, use a new `caching_sha2_password` test account. Request a verified connection first to exercise full authentication, then repeat with the same account for the fast path. Repeat on a freshly started disposable server with `require_secure_transport=ON`. A cold connection without TLS must stop before sending a full password. The fixture uses a temporary table and needs no permanent table privileges.

## Verify client certificates

Use a separate disposable instance with a server certificate for
`localhost`. Set up a test account requiring a password and a trusted
client certificate. Use a client CA separate from the server CA.
PostgreSQL can use a `hostssl` rule with `scram-sha-256 clientcert=verify-full`
and a matching certificate name. MySQL and MariaDB can use `REQUIRE X509`.
Keep the instance and its private files on the test machine.

Prepare two DER client leaves with matching DER keys. Sign the first for
client authentication with the configured client CA. Use a different,
untrusted issuer for the second. Set `DRIVER` to `postgres` or `mysql`.
Run the latter once for each MySQL and MariaDB instance.

```sh
build/rustv2 run tests/stages/database/mutual.rv -- "$DRIVER" "$TEST_PROJECT/.env" \
    "$TEST_PROJECT/ca.der" "$TEST_PROJECT/client.der" "$TEST_PROJECT/client-key.der" \
    "$TEST_PROJECT/other.der" "$TEST_PROJECT/other-key.der"
```

[mutual.rv](mutual.rv) checks rejection without a certificate and with
the unrelated certificate. It checks the accepted session's TLS status,
a bound Unicode query and a two-statement transaction. Repeat with a new
client leaf and key from the trusted issuer to exercise renewal. Keep the
existing server-only checks on accounts that allow that policy.

## Test SQL Server

Use a disposable local SQL Server with SQL authentication and a certificate
issued for the DNS name `localhost` by a test CA. Configure the endpoint
for encrypted TDS 7.4. Supply `DB_PORT`, `DB_NAME`, `DB_USER` and `DB_PASSWORD`
in the test project's ignored `.env`. Reserve a dedicated empty database
for this fixture. In it, create the following table and grant the test user
only SELECT, INSERT, UPDATE and DELETE on the table.

```sql
CREATE TABLE dbo.sample (
    id bigint PRIMARY KEY,
    label nvarchar(max)
);
```

```sh
build/rustv2 run tests/stages/database/mssql_live.rv -- "$TEST_PROJECT/.env" "$TEST_PROJECT/ca.der"
```

[The RustV program](mssql_live.rv) first checks that a mismatched name and
an unknown issuer fail. It verifies connection reuse, typed bound values,
fragmented packets and MAX chunks. A second result compares all 300 datetime
ticks per second and all 1,440 minutes in a day with the server's own date
and currency formatting. A duplicate key in the second statement
must discard the first insert. A successful transaction removes its own
test row. The fixture reserves ID 51403. Remove the disposable database,
test login and temporary CA after testing.
