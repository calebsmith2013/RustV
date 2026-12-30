# SMTP submission

[The mail client](lib.rv) authenticates a connection or submits a
plain-text message. It keeps server replies private. See the
[client guide](../README.md) for transport settings and trust files.

Run `make check-service-clients` for the SMTP exchange and TLS tests.
[The implicit TLS test](../../../tests/programs/service_clients/implicit.rv)
redirects the connection to a local test port.
