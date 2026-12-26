# HTTP transport

Outgoing requests, connection state, listening sockets and server execution connect
[the RustV http sources](../../../core/http/README.md) to the native SDK.

- [`http_client.rs`](http_client.rs)
- [`http_connection.rs`](http_connection.rs)
- [`http_listener.rv`](http_listener.rv) reads and writes bounded messages on either transport.
- [`http_server.rv`](http_server.rv) runs each plain or TLS connection inside the worker limit.

Build the two native RustV adapters with `make build/http_listener.rs build/http_server.rs`.
Check both transports with `python3 tools/contracts.py stdlib.http stdlib.https`.

See [the http API](../../../docs/api/http.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
