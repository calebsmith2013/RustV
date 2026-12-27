# crypto

Authenticate data and verify signatures. Import with `use std crypto;`.

[API guide](../../docs/api/crypto.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Seal a message | `crypto.random_bytes`, `crypto.seal`, `crypto.open` |
| Check a message with a shared key | `crypto.hkdf_sha256`, `crypto.hmac_sha256`, `crypto.verify_hmac_sha256` |
| Verify with a public key | `crypto.signing_key`, `crypto.signing_key_from_seed`, `crypto.public_key` |

## Source files

[`auth.rv`](auth.rv)

The [SDK adapter](../../stdlib/modules/hash/crypto.rv) links the implementation to the native runtime.

## Tests

[`stdlib.crypto`](../../tests/contracts/stdlib/crypto.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.crypto --stage 2
```
