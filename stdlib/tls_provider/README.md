# TLS provider interface

The SDK builds [this interface](lib.rv) for the functions used by
`rustls` and `rustls-webpki`. The Cargo package name lets both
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
| Certificates and handshake signatures | [Key selection](provider_signature.rv), [RSA](provider_rsa.rv), [signing and verification](provider_signed.rv) |

From the repository root with the native SDK built, run

```sh
python3 tools/contracts.py stdlib.tls_material stdlib.tls_provider --stage 2
python3 tests/library/tls_provider.py
python3 tests/library/tls_client.py
```

The provider test uses the OpenSSL command line to create temporary
certificate identities. The client test connects to a local TLS peer.
See [credits](../../CREDITS.md) for the reference projects and licenses.
