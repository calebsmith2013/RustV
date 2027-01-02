# net

Connect with TCP, UDP and WebSockets. Import with `use std net;`.

[API guide](../../docs/api/net.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Send a byte over TCP | `net.resolve`, `net.tcp_listen`, `net.tcp_connect` |
| [Upgrade an idle TCP stream](../../docs/api/net.md#upgrade-tcp-to-verified-tls) | `net.tcp_start_tls`, [`net.tcp_start_tls_pinned`](../../docs/api/net.md#pin-one-server-certificate), `net.tcp_start_tds_tls` |
| [Accept TLS connections](../../docs/api/net.md#accept-tls-connections) | `net.server_tls`, `net.tcp_server_tls`, `net.replace_tls` |
| [Require client certificates](../../docs/api/net.md#require-client-certificates) | `net.client_tls`, `net.client_matches`, `net.tcp_client_tls`, `net.server_mtls` |
| Exchange datagrams | `net.udp_bind`, `net.udp_send`, `net.udp_receive` |
| Exchange WebSocket messages | `net.ws_connect`, `net.ws_accept`, `net.ws_accept_origin`, `net.ws_text` |
| Exchange complete messages | `net.tcp_send_frame`, `net.tcp_receive_frame`, `net.tcp_read_exact` |
| Recognize a socket failure | `net.tcp_connect_detailed`, `net.tcp_read_detailed` |

## Source files

[`net.rv`](net.rv) [`net_lifetime.rv`](net_lifetime.rv) [`net_tls.rv`](net_tls.rv) [`net_socket.rv`](net_socket.rv) [`net_tds.rv`](net_tds.rv) [`tls_io.rv`](tls_io.rv) [`tls_material.rv`](tls_material.rv) [`websocket_frame.rv`](websocket_frame.rv) [`websocket_io.rv`](websocket_io.rv) [View all sources](.)

The [live session](../../stdlib/tls_sessions/README.md) passes bounded
messages to these policies. It keeps verifier and traffic key handles
separate from the async socket.

[Handshake phases](session_flow.rv) and [record limits](session_limits.rv)
control which messages the session can process before authentication.

[Session tickets](session_tickets.rv) and [retry checks](session_retry.rv)
bind a resumed or repeated handshake to the original client offer.

[Negotiation](session_negotiation.rv) selects a compatible cipher suite
and prefers a group with a usable key share.

[Hello messages](session_hello.rv) and [extension checks](session_extensions.rv)
negotiate TLS versions, check key shares and select application protocols.

[Handshake framing](session_wire.rv) and [certificate messages](session_credentials.rv)
check the declared lengths before exposing a message to verification.

[Handshake authentication](cert_handshake.rv) selects compatible keys
and constructs the signed input for each peer role.

[Traffic key schedules](tls_keys.rv) work with opaque provider handles
for the TLS 1.2 PRF and TLS 1.3 HKDF.

[TLS record policy](tls_frames.rv) checks frame lengths, builds associated
data, and reads the inner content type after authentication.

[TLS group selection](tls_groups.rv) checks the lengths and ordering of
both components of a hybrid key share before calling the provider.

The [HPKE schedule](hpke_schedule.rv) coordinates the
[TLS provider](../../stdlib/tls_provider/README.md) with opaque secret handles.

The [certificate verifier](../../stdlib/certificate_checks/README.md) uses
the [DER reader](cert_der.rv), [fields](cert_fields.rv), [UTC dates](cert_time.rv),
[identities](cert_names.rv), [constraints](cert_constraints.rv), [usage](cert_usage.rv),
[paths](cert_paths.rv), [signature profiles](cert_profiles.rv),
[revocations](cert_revocation.rv), [scope](cert_locations.rv) and
[timestamps](cert_timestamps.rv).

The [SDK adapter](../../stdlib/modules/net/net.rv) links the implementation to the native runtime.
Both native SDKs include socket lifetimes and WebSockets. The full SDK
adds TLS from `net_tls.rv` and SQL Server's TDS framing from `net_tds.rv`.

## Tests

[`stdlib.net`](../../tests/contracts/stdlib/net.rv) · [`stdlib.net_tds`](../../tests/contracts/stdlib/net_tds.rv) · [`stdlib.websocket`](../../tests/contracts/stdlib/websocket.rv) · [`stdlib.websocket_io`](../../tests/contracts/stdlib/websocket_io.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.cert_policy stdlib.certificate_checks --stage 2
python3 tools/contracts.py stdlib.net stdlib.net_lifetime stdlib.net_tds stdlib.tls_io stdlib.tls_material stdlib.tls_provider stdlib.websocket --stage 2
```
