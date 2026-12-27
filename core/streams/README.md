# streams

Compose byte readers and writers. Import with `use std streams;`.

[API guide](../../docs/api/streams.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read a header and copy the body | `streams.from_bytes`, `streams.sink`, `streams.contents` |
| Write a custom reader and writer | `streams.read_chunk` |
| Copy a staged file | `streams.Input`, `streams.Output` |
| Resume from saved memory state | `streams.Memory`, `streams.Sink`, `streams.BufferedReader` |

## Source files

[`streams.rv`](streams.rv)

The [SDK adapter](../../stdlib/modules/types/streams.rv) links the implementation to the native runtime.

## Tests

[`stdlib.streams`](../../tests/contracts/stdlib/streams.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.streams --stage 2
```
