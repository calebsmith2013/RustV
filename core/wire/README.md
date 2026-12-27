# wire

Frame a serial stream. Import with `use std wire;`.

[API guide](../../docs/api/wire.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect the encoded bytes | `wire.stuff`, `wire.unstuff`, `wire.frame` |
| Recover after a damaged packet | `wire.decoder`, `wire.feed`, `wire.pending` |

## Source files

[`wire.rv`](wire.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.wire`](../../tests/contracts/stdlib/wire.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.wire --stage 2
```
