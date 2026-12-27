# strokes

Work with pen and pointer strokes. Import with `use std strokes;`.

[API guide](../../docs/api/strokes.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Measure a contact | `strokes.stroke`, `strokes.append`, `strokes.count` |
| Prepare a drawing | `strokes.points`, `strokes.smooth`, `strokes.fit` |

## Source files

[`strokes.rv`](strokes.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.strokes`](../../tests/contracts/stdlib/strokes.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.strokes --stage 2
```
