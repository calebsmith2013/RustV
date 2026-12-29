# cron

Schedule recurring jobs. Import with `use std cron;`.

[API guide](../../docs/api/cron.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read a five-field expression | `cron.parse`, `cron.matches` |
| Find upcoming times | `cron.next`, `cron.upcoming` |

## Source files

[`cron.rv`](cron.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.cron`](../../tests/contracts/stdlib/cron.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.cron --stage 2
```
