# json

Parse, query and serialize JSON. Import with `use std json;`.

[API guide](../../docs/api/json.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Walk a response and check field types | `json.parse`, `json.get`, `json.pointer` |
| Change a field and print the result | `json.parse_bytes`, `json.keys`, `json.text` |
| Encode typed records | `json.encode_record`, `json.encode_record_pretty` |
| Decode a known shape | `json.decode`, `json.from_value` |
| Read and change a nested value | `json.pointer_text`, `json.pointer_parts`, `json.decode_at` |
| Read records one at a time | `json.decode_bytes`, `json.stream`, `json.stream_bytes` |
| Feed a stream in chunks | `json.buffer`, `json.feed`, `json.buffered` |
| Exchange JSON Lines | `json.encode_lines`, `json.decode_lines` |
| Check a measurement | `json.number_between`, `json.fixed`, `json.real` |
| Preserve original field spelling | `json.raw_field`, `json.raw_array` |
| Remove fields by name | `json.redact_keys` |
| Save a bounded snapshot | `json.store_zstd`, `json.read_zstd` |

## Source files

[`json.rv`](json.rv) [`json_access.rv`](json_access.rv) [`json_compact.rv`](json_compact.rv) [`json_encode.rv`](json_encode.rv) [`json_numbers.rv`](json_numbers.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/json/api.rv) links the implementation to the native runtime.

[`json_literal.rv`](json_literal.rv) decodes a bounded quoted string at a byte offset for [web services](../webapp/README.md) and [model weight headers](../safetensors/README.md). These readers preserve the spelling of integer tokens and reject repeated decoded names.

## Tests

[`stdlib.json`](../../tests/contracts/stdlib/json.rv) · [`stdlib.json_limits`](../../tests/contracts/stdlib/json_limits.rv) · [`stdlib.json_roundtrip`](../../tests/contracts/stdlib/json_roundtrip.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.json stdlib.json_limits stdlib.json_roundtrip --stage 2
```
