# case

Convert identifier case. Import with `use std case;`.

[API guide](../../docs/api/case.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Split names and preserve words | `case.words` |
| Format an identifier | `case.snake`, `case.camel`, `case.pascal` |

## Source files

[`case.rv`](case.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.case`](../../tests/contracts/stdlib/case.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.case --stage 2
```
