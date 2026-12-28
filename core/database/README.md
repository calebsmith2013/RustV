# Database modules

Import [`std db`](../../docs/api/db.md) for checked identifiers, SQL templates, nullable values and result tables. The driver is a separate import. See [Connect to databases](../../docs/databases.md) for settings and transport limits.

| Source | Responsibility |
| --- | --- |
| [db.rv](db.rv) | Validate settings and construct parameterized statements. Check row shape and result column names. |
| [db_client.rv](db_client.rv) | Shared [connection checks](../../docs/databases.md#choose-a-connection), deadlines, reads and result limits for all three wire clients. |
| [db_text_protocol.rv](db_text_protocol.rv) | PostgreSQL and MySQL UTF-8 fields, transactions and [certificate-authenticated sessions](../../docs/databases.md#authenticate-with-a-client-certificate). |
| [sqlite_policy.rv](sqlite_policy.rv) | Check SQLite scalar bindings, operation permissions and byte and row limits for both SDK packages. |
| [postgres](postgres/) | PostgreSQL startup, SCRAM and extended text queries. |
| [mysql](mysql/) | MySQL and MariaDB authentication, statement preparation and binary rows. |
| [mssql](mssql/) | SQL Server over verified TLS, Data API builder and standalone TDS packets. |

The native SDK translates each driver with its private fragments in [mk/library.mk](../../mk/library.mk). Keep public names in the compiler registry and distinguish them from the private helpers beginning with `_`. SQLite file access lives in [the SDK packages](../../stdlib/packages/).

Run `python3 tools/contracts.py stdlib.db --stage 2` after building the compiler. The [optional server tests](../../tests/stages/database/) run separately.
