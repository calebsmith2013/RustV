# TLS sessions

The SDK builds `rustv_tls` for the [TCP transport](../modules/net/tls_client.rv),
WebSocket, HTTPS and database clients. Each [configuration](session_config.rv)
owns its identity, trust policy, algorithm choices and session cache.
A replacement configuration starts with an empty cache. Bound client
identities authenticate on every connection.

| Responsibility | Implementation |
| --- | --- |
| TLS 1.2 and 1.3 handshake ordering | [Message selection, transcript order and transitions](../../core/net/session_flow.rv) and [session callbacks](session_messages.rv) |
| Version, cipher, ALPN, group and certificate status negotiation | [RustV policy](../../core/net/session_negotiation.rv), [client](session_initiator.rv) and [server](session_responder.rv) |
| Chain and name verification, proof of possession | [Peer authentication](session_authentication.rv) and [certificate checks](../certificate_checks/README.md) |
| Transcript, key changes and protected records | [Traffic keys](session_traffic.rv), [records](session_records.rv) and [provider](../tls_provider/README.md) |
| Resumption and retries | [Cache](session_cache.rv), [tickets](../../core/net/session_tickets.rv) and [retry policy](../../core/net/session_retry.rv) |
| Partial reads, writes and shutdown | [Session I/O](session_io.rv) and [socket polling](../../core/net/tls_io.rv) |

`Config::pinned_server` takes an independently obtained DER server
certificate. The exact certificate replaces the issuer path. RustV checks
the leaf role, time, key usages, distrust list and subject alternative
name. The peer still has to prove possession of its private key. These
connections always perform a full handshake, including after rotation.
Update the local pin before using a replacement certificate.

The RustV policy runs with bounded handshake messages and opaque keys.
Native RustV adapters retain the socket buffers, platform verifiers,
monotonic clock, AWS-LC handles and host ABI. The server stores opaque
session IDs locally. TLS 1.3 tickets are single use. This profile
rejects early application data, renegotiation and post-handshake
client authentication. Only a valid Finished enables application reads.

Native applications using the upstream `rustls` API must bring their own
dependency. RustV programs keep the same public networking interfaces.
The [service SDK](../modules/openssl/tls.rv) uses OpenSSL separately.

Run the local checks from the repository root after building the SDK.
OpenSSL supplies temporary identities for the tests.

```sh
python3 tools/contracts.py stdlib.session_wire stdlib.session_flow stdlib.tls_sessions --stage 2
python3 tests/library/tls_provider.py
python3 tests/library/tls_client.py
```
