# encoding

Convert text, bytes and digests. Import with `use std encoding;`.

[API guide](../../docs/api/encoding.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Send text through a binary field | `encoding.bytes`, `encoding.text`, `encoding.base64` |
| Decode a legacy record | `encoding.decode_utf16`, `encoding.hex_int`, `encoding.u64_le` |
| Pack a score and a color | `encoding.uint_le`, `encoding.uint_be`, `encoding.read_uint_le` |
| Compare two digest formats | `encoding.sha1`, `encoding.sha256` |
| Hash separate buffers in order | `encoding.sha1_parts`, `encoding.sha256_parts`, `encoding.sha1_bucket` |
| Open an authenticated message | `encoding.open_aes256_gcm` |

## Source files

[`encoding.rv`](encoding.rv)

The [SDK adapter](../../stdlib/modules/encoding/encoding.rv) links the implementation to the native runtime.

## Tests

[`stdlib.encoding`](../../tests/contracts/stdlib/encoding.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.encoding --stage 2
```
