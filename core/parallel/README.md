# parallel

Run iterator work on a pool. Import with `use std parallel;`.

[API guide](../../docs/api/parallel.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Take a prefix | `parallel.map` |
| Transform selected values | `parallel.filter`, `parallel.filter_map` |
| Handle a failed batch | `parallel.try_map` |
| Combine adjacent values | `parallel.reduce` |
| Visit every item | `parallel.try_for_each` |

## Source files

[`parallel.rv`](parallel.rv)

The [SDK adapter](../../stdlib/modules/command_modules.rv) links the implementation to the native runtime.

## Tests

[`stdlib.parallel`](../../tests/contracts/stdlib/parallel.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.parallel --stage 2
```
