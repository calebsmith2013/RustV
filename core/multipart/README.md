# multipart

Upload files with multipart forms. Import with `use std multipart;`.

[API guide](../../docs/api/multipart.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Round trip a form | `multipart.field`, `multipart.file`, `multipart.encode` |
| Bind text controls | `multipart.bind` |
| Process a body in chunks | `multipart.decoder`, `multipart.feed` |

## Source files

[`multipart.rv`](multipart.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.multipart`](../../tests/contracts/stdlib/multipart.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.multipart --stage 2
```
