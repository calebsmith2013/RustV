# source

Inspect and edit RustV source. Import with `use std source;`.

[API guide](../../docs/api/source.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Locate a call and its arguments | `source.identifier`, `source.tokenize`, `source.matching` |
| Read and generate literals | `source.integer`, `source.quote`, `source.unquote` |
| Apply a focused edit | `source.rewrite`, `source.rename_tokens` |

## Source files

[`source.rv`](source.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.source`](../../tests/contracts/stdlib/source.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.source --stage 2
```
