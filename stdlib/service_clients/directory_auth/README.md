# Directory authentication

[The LDAP client](lib.rv) performs a simple bind over TLS and allows a
single equality search after authentication. [The peer adapter](peer.rv)
connects it to the host TLS provider. The application supplies the
trusted certificate and directory settings.

See the [client guide](../README.md) for configuration. Run
`make check-service-clients` for the loopback directory tests.
