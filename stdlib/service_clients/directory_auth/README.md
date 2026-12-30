# Directory authentication

[The LDAP client](lib.rv) performs a simple bind over TLS and allows a
single equality search after authentication. The SDK handles StartTLS,
implicit TLS and [exact certificate pins](../../../docs/api/net.md#pin-one-server-certificate)
on one shared connection. The application supplies the trusted
certificate and directory settings.

See the [client guide](../README.md) for configuration. Run
`make check-service-clients` for the loopback directory tests.
