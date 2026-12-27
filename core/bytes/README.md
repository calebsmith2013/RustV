# bytes

Inspect and slice binary data. Import with `use std bytes;`.

[API guide](../../docs/api/bytes.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build and inspect a buffer | `bytes.from_octets`, `bytes.join`, `bytes.concat` |
| Decide how to display bytes | `bytes.valid_utf8`, `bytes.utf8_lossy` |
| Split a binary record | `bytes.find`, `bytes.rfind`, `bytes.split_once` |
| Check a fixed header before indexing | `bytes.starts_with`, `bytes.ends_with`, `bytes.index` |
| Locate separators and validate a field | `bytes.find_not`, `bytes.find_byte`, `bytes.option_in_set` |
| Compare chunks with sliding windows | `bytes.chunks`, `bytes.chunks_exact`, `bytes.windows` |
| Read lines without decoding the file | `bytes.first_lines`, `bytes.iter_first_lines`, `bytes.line_range` |
| Preview printable runs | `bytes.ascii_runs` |

## Source files

[`bytes.rv`](bytes.rv) [`byte_integer.rv`](byte_integer.rv) [`byte_runs.rv`](byte_runs.rv) [`byte_search.rv`](byte_search.rv) [`byte_segments.rv`](byte_segments.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/bytes/adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.bytes`](../../tests/contracts/stdlib/bytes.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.bytes --stage 2
```
