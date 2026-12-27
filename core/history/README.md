# history

Give an edit an undo button. Import with `use std history;`.

[API guide](../../docs/api/history.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Step through the names of a boat | `history.start`, `history.record`, `history.can_undo` |
| Keep a redo after an unchanged edit | `history.record_if_changed`, `history.clear` |
| Check a move before saving it | `history.edit`, `history.try_edit` |

## Source files

[`history.rv`](history.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.history`](../../tests/contracts/stdlib/history.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.history --stage 2
```
