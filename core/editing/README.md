# editing

Edit a line of text. Import with `use std editing;`.

[API guide](../../docs/api/editing.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Replace a selection | `editing.select`, `editing.ordered`, `editing.selected` |
| Move by words and extend a selection | `editing.word_boundary`, `editing.navigate`, `editing.erase` |

## Source files

[`editing.rv`](editing.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.editing`](../../tests/contracts/stdlib/editing.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.editing --stage 2
```
