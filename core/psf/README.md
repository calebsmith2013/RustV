# psf

Read, draw and write PC Screen Fonts. Import with `use std psf;`.

[API guide](../../docs/api/psf.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Find a glyph by text | `psf.parse`, `psf.lookup` |
| Draw and encode glyphs | `psf.render`, `psf.encode` |

## Source files

[`psf.rv`](psf.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.psf`](../../tests/contracts/stdlib/psf.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.psf --stage 2
```
