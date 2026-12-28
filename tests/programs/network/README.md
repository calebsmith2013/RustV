# Network programs

Client, server and URL handling fixtures for the networking drivers.

- [`http_client.rv`](http_client.rv)
- [`http_server.rv`](http_server.rv)
- [`net.rv`](net.rv)
- [Standalone TCP, UDP and encoding checks](standalone.rv) run from the relocated [command SDK test](../../sdk/standalone.py).
- [Standalone HTTP](standalone_http.rv) checks HTTP and WebSocket traffic on loopback. It also checks that HTTPS and WSS open no socket without a TLS provider.
- [`url_segments.rv`](url_segments.rv)

[Program index](../README.md) · [Test drivers](../../README.md)
