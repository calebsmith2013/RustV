# Per-user vault storage

[vault.rv](vault.rv) loads, updates and publishes the user's vault under
a lock. The [core module](../../../core/vault/) defines the entry operations.
An absent entry and a failed read have different results. Use `vault.names`
when only the names are needed.

Unix and Windows use separate storage backends. The
[unsupported target adapter](../platform/admin_unavailable.rv) reports an
error on hosts without a vault. Tests use disposable data directories.

See the [vault API](../../../docs/api/vault.md) and run
`python3 tools/contracts.py stdlib.vault`.
