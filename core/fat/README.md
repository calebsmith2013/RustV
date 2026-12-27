# fat

Read and build FAT volumes. Import with `use std fat;`.

[API guide](../../docs/api/fat.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Make a small data volume | `fat.build`, `fat.parse`, `fat.geometry` |

## Source files

[`fat.rv`](fat.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.fat`](../../tests/contracts/stdlib/fat.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.fat --stage 2
```
