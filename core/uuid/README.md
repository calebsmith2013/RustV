# uuid

Generate, parse and inspect UUIDs. Import with `use std uuid;`.

[API guide](../../docs/api/uuid.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Derive an identifier from a name | `uuid.namespace`, `uuid.v3`, `uuid.v5` |
| Convert between wire formats | `uuid.parse`, `uuid.bytes`, `uuid.from_bytes` |
| Inspect version and variant bits | `uuid.nil`, `uuid.max`, `uuid.version` |
| Decode a timestamp and node | `uuid.timestamp`, `uuid.unix_ms`, `uuid.node` |
| Generate random and time-based UUIDs | `uuid.v1`, `uuid.v4`, `uuid.v6` |
| Share a node across time layouts | `uuid.random_node`, `uuid.v1_with_node`, `uuid.v6_with_node` |

## Source files

[`uuid.rv`](uuid.rv)

The [SDK adapter](../../stdlib/modules/identifiers/uuid.rv) links the implementation to the native runtime.

## Tests

[`stdlib.uuid`](../../tests/contracts/stdlib/uuid.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.uuid --stage 2
```
