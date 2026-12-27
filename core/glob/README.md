# glob

Match and discover paths. Import with `use std glob;`.

[API guide](../../docs/api/glob.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Collect matches or stop at the first | `glob.paths`, `glob.open`, `glob.next` |
| Filter a list of names | `glob.matches_segments` |

## Source files

[`glob.rv`](glob.rv)

The [SDK adapter](../../stdlib/modules/fs/glob.rv) links the implementation to the native runtime.

## Tests

[`stdlib.glob`](../../tests/contracts/stdlib/glob.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.glob --stage 2
```
