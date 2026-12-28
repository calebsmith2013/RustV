# PostgreSQL

[postgres.rv](postgres.rv) frames Parse, Bind, Describe, Execute and Sync and checks the server response sequence. [postgres_auth.rv](postgres_auth.rv) negotiates TLS before startup for `db.Remote` and verifies the server signature during SCRAM-SHA-256. The [shared transport](../db_client.rv) restricts plaintext to IPv4 loopback. A [client certificate](../../../docs/api/postgres.md#present-a-client-certificate) can accompany a SCRAM login over verified TLS.

Read the [API guide](../../../docs/api/postgres.md) before choosing authentication settings. Run `python3 tools/contracts.py stdlib.postgres --stage 2` for scripted exchanges, message boundaries, null handling and rejected credentials. The [live test](../../../tests/stages/database/pg_live.rv) creates a temporary table in a disposable database.
