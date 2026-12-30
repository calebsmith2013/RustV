# TLS provider interface

The SDK builds [this interface](lib.rv) for the functions used by
[`rustv_tls`](../tls_sessions/README.md) and `rustls-webpki`. The Cargo package name lets both
consumers use a single copy. It supports the SDK's TLS feature set.
Native applications using other `aws-lc-rs` APIs should supply their
own dependency.

[Buffer and wire checks](../../core/net/tls_material.rv) run in RustV.
The native adapters hold borrowed buffers, opaque keys and provider
contexts. The [AWS-LC driver](../aws_lc_driver/README.md) supplies the
cryptographic operations and randomness. The SDK uses the mainline
provider and makes no FIPS validation claim.

| Operation | Source |
| --- | --- |
| Transcript hashes and key schedule | [Digest](provider_digest.rv), [HMAC](provider_mac.rv), [HKDF](provider_extract.rv), [TLS 1.2 PRF](provider_prf.rv) |
| Records and QUIC | [AEAD](provider_aead.rv), [header protection](provider_quic.rv) |
| Session tickets | [IV](provider_iv.rv), [cipher](provider_cipher.rv) |
| Key exchange and HPKE | [Handle lifetime](provider_keys.rv), [agreement](provider_agreement.rv), [curves](provider_curves.rv), [encoding](provider_encoding.rv), [ML-KEM](provider_kem.rv) |
| Traffic secrets | [TLS key schedules](../../core/net/tls_keys.rv), [HKDF and proofs](provider_schedule.rv), [TLS 1.2 PRF](provider_legacy.rv) |
| TLS records | [Cipher suites and framing](../../core/net/tls_frames.rv), [directional keys](provider_frames.rv) |
| TLS key shares | [Group policy and wire format](../../core/net/tls_groups.rv), [one-use key handles](provider_groups.rv) |
| Base-mode HPKE | [Profiles](provider_hpke.rv), [schedule](../../core/net/hpke_schedule.rv), [secret handles](provider_hpke_schedule.rv), [message contexts](provider_hpke_context.rv) |
| Certificates and handshake signatures | [Key selection](provider_signature.rv), [RSA](provider_rsa.rv), [signing and verification](provider_signed.rv) |
| Message signatures | [Pinned public keys and private key pairing](provider_messages.rv) |

[TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html#section-7.1)
binds handshake, application and resumption keys to different transcript
hashes. [Extended master secrets](https://www.rfc-editor.org/rfc/rfc7627.html)
bind the TLS 1.2 master secret to the initial handshake. RustV supplies
the labels and ordering. The native provider clears the secret buffers.

TLS record keys keep separate sequence numbers per direction and
generation. [TLS 1.2 AES-GCM](https://www.rfc-editor.org/rfc/rfc5288.html)
transmits the final eight nonce bytes. [ChaCha20-Poly1305](https://www.rfc-editor.org/rfc/rfc7905.html)
and [TLS 1.3](https://www.rfc-editor.org/rfc/rfc8446.html) combine the
fixed IV with the sequence number. A failed opening retires its key.

The [named groups](https://www.iana.org/assignments/tls-parameters/tls-parameters.xhtml)
include P-256, P-384, X25519, ML-KEM-768, ML-KEM-1024 and their
three TLS hybrids. A client can advertise a hybrid's classical share
separately. Both choices consume the same offer. The handshake must
verify that the server selected an advertised group.

The [RFC 9180](https://www.rfc-editor.org/rfc/rfc9180.html) base-mode
interface supports P-256, P-384, P-521 and X25519 with AES-128-GCM,
AES-256-GCM and ChaCha20-Poly1305. Each side uses the same RustV
schedule. A context accepts sequence numbers 0 through 4294967294.
Create a fresh context before the next message. A failed authentication
does not advance the receiver. Use a fresh sender after a provider error.

From the repository root with the native SDK built, run

```sh
python3 tools/contracts.py stdlib.tls_material stdlib.tls_provider --stage 2
python3 tests/library/tls_provider.py
python3 tests/library/tls_client.py
```

The provider test uses the OpenSSL command line to create temporary
certificate identities. It checks complete and resumed sessions for all
compatible suite and group pairs, key changes and fixed ciphertext vectors.
For cross-provider checks, add `--reference-sdk PATH` to `tls_provider.py`.
Use the build directory of an earlier SDK containing the original
Rustls 0.23.49 source archive. The test verifies the archive, compiles
the reference in a temporary directory and runs the HPKE, record and
key exchange comparisons. The client test connects to a local TLS peer.
See [credits](../../CREDITS.md) for the reference projects and licenses.
