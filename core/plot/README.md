# plot

Plot sampled signals. Import with `use std plot;`.

[API guide](../../docs/api/plot.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Draw a trace | `plot.trace`, `plot.length`, `plot.sample` |
| Inspect and move a window | `plot.index_at`, `plot.column`, `plot.zoom` |
| Read a logarithmic scale | `plot.logarithmic`, `plot.marks`, `plot.value_at` |
| Measure a signal and find triggers | `plot.summarize`, `plot.fit`, `plot.crossings` |

## Source files

[`plot.rv`](plot.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.plot`](../../tests/contracts/stdlib/plot.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.plot --stage 2
```
