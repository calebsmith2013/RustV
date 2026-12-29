# calendar

Work with Gregorian dates. Import with `use std calendar;`.

[API guide](../../docs/api/calendar.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Convert dates to day numbers | `calendar.days_from_epoch`, `calendar.from_epoch_days` |
| Work with ISO weeks | `calendar.iso_week`, `calendar.from_iso_week` |

## Source files

[`calendar.rv`](calendar.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.calendar`](../../tests/contracts/stdlib/calendar.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.calendar --stage 2
```
