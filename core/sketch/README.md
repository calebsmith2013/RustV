# sketch

Summarize large streams. Import with `use std sketch;`.

[API guide](../../docs/api/sketch.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check membership | `sketch.bloom`, `sketch.bloom_has` |
| Estimate counts | `sketch.count_min_get`, `sketch.hyperloglog_count` |

## Source files

[`sketch.rv`](sketch.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.sketch`](../../tests/contracts/stdlib/sketch.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.sketch --stage 2
```
