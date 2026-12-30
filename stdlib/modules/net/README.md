# Network adapters

Host sockets, local transports, TLS clients and servers and WebSocket integration connect
[the RustV net sources](../../../core/net/README.md) to the native SDK.

The standalone kit uses the same TCP, UDP, WebSocket, resolver and readiness code.
The [loopback tests](../../../tests/programs/network/standalone.rv)
exercise it without a transport provider. The [HTTP tests](../../../tests/programs/network/standalone_http.rv)
include a WebSocket round trip. Only the full adapter links TLS.

- [net.rv](net.rv) coordinates socket lifetime, close signals and deadlines shared by cloned handles.
- [TCP streams](tcp_stream.rv) try resolved addresses in order and keep separate read and write registrations. Check [TCP transfers](../../../tests/programs/runtime/modules/tcp_stream.rv) for timeouts, half-closes and short writes.
- [Socket operations](net_host.rv) bind TCP and UDP, resolve addresses and transfer ownership of a plaintext socket during a verified upgrade.
- [TLS identities](tls_identity.rv) load and rotate server chains, preserve the client CA and bind client keys to a verified server name and trust policy.
- [TLS transport](tls_client.rv) supplies the asynchronous read, write, flush and shutdown operations that the RustV state machine requests from the [session](../../tls_sessions/README.md).
- [Shared writes](net_output.rv) pass partial prefix and payload writes back to the RustV write loop.
- [Local sockets](local_socket.rv) connect processes on one host. On Unix the [readiness queue](../platform/socket_ready.rv) handles accepts, reads and writes. The [Windows adapter](local_socket_windows.rv) uses private named pipes and shares the [completion queue](../platform/pipe_jobs.rv).
- [WebSockets](net_websocket.rv) connect the frame parser to sockets and verified TLS.

The socket and TLS sources use native RustV. [Socket I/O](socket_io.rv) polls one operation at a time and discards unused receive space on cancellation. `make build/net_host.rs build/socket_io.rs build/tls_client.rs` lowers them into the SDK build directory. Run `python3 tools/contracts.py stdlib.net stdlib.net_tls stdlib.https` for local connection tests.

See [the net API](../../../docs/api/net.md) for caller-visible
behavior and [the adapter index](../README.md) for shared build inputs.
