# archive

Write compressed tar archives. Import with `use std archive;`.

[API guide](../../docs/api/archive.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Publish an archive with a file and a link | `archive.create`, `archive.file`, `archive.link` |
| Choose permissions for the output file | `archive.create_with_mode` |

## Source files

[`archive.rv`](archive.rv)

The [SDK adapter](../../stdlib/modules/archive/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.archive`](../../tests/contracts/stdlib/archive.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.archive --stage 2
```
