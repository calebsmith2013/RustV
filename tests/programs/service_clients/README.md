# Service client programs

[The client smoke test](clients.rv) exercises the five optional packages.
The [password](passwords.rv) and [token](tokens.rv) programs check local
operations. The [directory](directory.rv), [mail](smtp.rv), [implicit TLS](implicit.rv)
and [SAML](exchange.rv) programs exchange test data with the
[protocol harness](../../sdk/service_clients.py).

Run `make check-service-clients` from the repository root. See the
[service client guide](../../../stdlib/service_clients/README.md) for host
requirements.
