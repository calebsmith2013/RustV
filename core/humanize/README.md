# humanize

Format sizes, durations and counts for people. Import with `use std humanize;`.

[API guide](../../docs/api/humanize.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Format byte counts and durations | `humanize.size`, `humanize.duration` |
| Spell out numbers | `humanize.words`, `humanize.ordinal` |

## Source files

[`humanize.rv`](humanize.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.humanize`](../../tests/contracts/stdlib/humanize.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.humanize --stage 2
```
