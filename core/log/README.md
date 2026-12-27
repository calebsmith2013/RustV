# log

Write task diagnostics. Import with `use std log;`.

[API guide](../../docs/api/log.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Choose a level for a message | `log.info`, `log.debug`, `log.warn` |

## Source files

[`log.rv`](log.rv)

The [SDK adapter](../../stdlib/modules/log/log.rv) links the implementation to the native runtime.

## Tests

[`stdlib.log`](../../tests/contracts/stdlib/log.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.log --stage 2
```
