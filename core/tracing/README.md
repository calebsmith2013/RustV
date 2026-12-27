# tracing

Record events and spans. Import with `use std tracing;`.

[API guide](../../docs/api/tracing.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Follow a request | `tracing.filter`, `tracing.enabled`, `tracing.span` |
| Build records directly | `tracing.Filter`, `tracing.Span` |

## Source files

[`tracing.rv`](tracing.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.tracing`](../../tests/contracts/stdlib/tracing.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.tracing --stage 2
```
