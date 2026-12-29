# bigdecimal

Calculate with exact decimal numbers. Import with `use std bigdecimal;`.

[API guide](../../docs/api/bigdecimal.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Parse decimal numbers without losing digits | `bigdecimal.parse`, `bigdecimal.to_text` |
| Round and share an amount | `bigdecimal.round`, `bigdecimal.allocate` |

## Source files

[`bigdecimal.rv`](bigdecimal.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.bigdecimal`](../../tests/contracts/stdlib/bigdecimal.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.bigdecimal --stage 2
```
