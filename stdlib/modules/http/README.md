# HTTP transport

Outgoing requests, connection state, listening sockets and server execution connect
[the RustV http sources](../../../core/http/README.md) to the native SDK.

The [command SDK](../../../docs/toolchain.md#build-a-standalone-command-sdk)
can serve and call plain HTTP. It excludes TLS listener functions, and its
outbound client rejects a secure target before the pool or resolver sees it.
Run the [isolated command checks](../../../tests/programs/network/standalone_http.rv)
to check both decisions.

- [http.rv](http.rv) binds the public HTTP interface to the selected host transports.
- [http_client.rv](http_client.rv) manages request deadlines, response cursors, cancellation and retry timing.
- [http_connection.rv](http_connection.rv) keeps idle sockets separate by peer and drives partial response reads.
- [http_verifier.rv](http_verifier.rv) keeps the [RustV handshake checks](../../tls_sessions/README.md) when an OS API validates server trust. [http_apple.rv](http_apple.rv) invokes Security.framework and [http_windows.rv](http_windows.rv) invokes Crypt32 with the [RustV peer evidence](../../../core/http/trust_peer.rv). On Android, [trust.rv](../../android/trust.rv) uses the app's Java trust manager. [Register the VM](../../android/README.md#full-sdk-https) before use.
- [`http_listener.rv`](http_listener.rv) reads and writes bounded messages on either transport.
- [`http_server.rv`](http_server.rv) runs each plain or TLS connection inside the worker limit.

Build the native RustV adapters with `make build/host_http_client.rs build/host_http_connection.rs build/http_listener.rs build/http_server.rs`.
Check both transports with `python3 tools/contracts.py stdlib.http stdlib.https`.

See [the http API](../../../docs/api/http.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
