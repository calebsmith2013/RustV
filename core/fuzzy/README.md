# fuzzy

Measure text similarity and rank fuzzy matches. Import with `use std fuzzy;`.

[API guide](../../docs/api/fuzzy.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Measure edit distance | `fuzzy.levenshtein`, `fuzzy.levenshtein_within` |
| Rank and mark matches | `fuzzy.rank`, `fuzzy.highlight` |

## Source files

[`fuzzy.rv`](fuzzy.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.fuzzy`](../../tests/contracts/stdlib/fuzzy.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.fuzzy --stage 2
```
