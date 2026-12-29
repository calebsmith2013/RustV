# cbor

Encode and decode CBOR. Import with `use std cbor;`.

[API guide](../../docs/api/cbor.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Decode a sequence of values | `cbor.decode_sequence` |
| Write maps in deterministic order | `cbor.encode_deterministic`, `cbor.is_deterministic` |

## Source files

[`cbor.rv`](cbor.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.cbor`](../../tests/contracts/stdlib/cbor.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.cbor --stage 2
```
