# TLS certificate checks

The SDK builds [this adapter](lib.rv) for the hosted TLS profiles used by
[RustV TLS](../tls_sessions/README.md). It publishes the `webpki` library name to the local workspace.
Native applications that need other features or providers from upstream
`rustls-webpki` should supply their own dependency.

RustV checks the original encoded certificate before passing its signed
bytes to the [TLS provider](../tls_provider/README.md). Only application
or platform roots can terminate a chain. A peer cannot grant itself trust
by sending a root certificate. The caller selects the intended purpose,
reference name, verification time and any local revocation lists.
No check downloads issuers or revocation lists.

| Check | RustV implementation | Native interface |
| --- | --- | --- |
| Original DER spans and expiry | [Values](../../core/net/cert_der.rv), [fields](../../core/net/cert_fields.rv), [UTC](../../core/net/cert_time.rv) | [Certificates](lib.rv), [errors](certificate_errors.rv) |
| Server identity and purpose | [Names](../../core/net/cert_names.rv), [roles](../../core/net/cert_usage.rv), [constraints](../../core/net/cert_constraints.rv) | [Identities](certificate_identities.rv) |
| Trust paths | [Path search, work limits and diagnostic priority](../../core/net/cert_paths.rv) | [Borrowed issuers](certificate_paths.rv) |
| Handshake authentication | [Schemes and signed inputs](../../core/net/cert_handshake.rv) | [Peer signatures](certificate_handshake.rv), [local keys](certificate_signers.rv) |
| Signatures | [Algorithm selection](../../core/net/cert_profiles.rv) | [Provider profiles](certificate_algorithms.rv), [verification](certificate_signatures.rv) |
| Direct revocation lists | [Serial indexes and revocation policy](../../core/net/cert_revocation.rv), [distribution points](../../core/net/cert_locations.rv) | [Lists](certificate_lists.rv), [entries](certificate_entries.rv) |
| Certificate transparency | [Metadata](../../core/net/cert_timestamps.rv) | [Timestamp iterator](certificate_timestamps.rv) |

For [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html#section-4.4.3),
bind the transcript hash to the signer's role and require the named
curve for ECDSA. TLS 1.2 authenticates the original ECDHE parameters
and permits [other ECDSA curves](https://www.rfc-editor.org/rfc/rfc8422.html).
Checking the handshake signature proves possession of a key. Verify the
certificate path and intended identity independently.

The timestamp iterator reads log IDs and times. It does not establish
trust in a log or verify an SCT signature. AWS-LC verifies certificate,
revocation list and handshake signatures. See the [credits](../../CREDITS.md)
for the eight distrusted public keys and their license.

From the repository root with the native SDK built, run

```sh
python3 tools/contracts.py stdlib.cert_policy stdlib.certificate_checks --stage 2
python3 tests/library/tls_provider.py
python3 tests/library/tls_client.py
```

The [policy](../../tests/contracts/stdlib/cert_policy.rv) and
[adapter](../../tests/contracts/certificate_device.rv) tests share
[public fixtures](../../tests/contracts/stdlib/certs/). They use a
fixed time range, a test root and one constrained issuer. The two
signed lists differ on the revocation of serial 128. No private key
or system trust change is required.
