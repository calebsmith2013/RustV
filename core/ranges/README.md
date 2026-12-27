# ranges

Work with spans and coverage. Import with `use std ranges;`.

[API guide](../../docs/api/ranges.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Describe a span | `ranges.from_length`, `ranges.length`, `ranges.contains` |
| Combine selections | `ranges.normalize`, `ranges.union`, `ranges.intersection` |
| Find time for a task | `ranges.gaps`, `ranges.first_fit`, `ranges.schedule` |
| Measure simultaneous use | `ranges.coverage`, `ranges.peak`, `ranges.at_least` |
| Index a sparse selection | `ranges.index`, `ranges.locate`, `ranges.rank` |
| Select runs in a list | `ranges.runs`, `ranges.gather`, `ranges.remove` |

## Source files

[`ranges.rv`](ranges.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.ranges`](../../tests/contracts/stdlib/ranges.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.ranges --stage 2
```
