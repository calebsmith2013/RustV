# diff

Compare sequences and text and apply patches. Import with `use std diff;`.

[API guide](../../docs/api/diff.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Write and apply a patch | `diff.unified`, `diff.apply` |
| Resolve a three-way merge | `diff.three_way`, `diff.resolve` |

## Source files

[`diff.rv`](diff.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.diff`](../../tests/contracts/stdlib/diff.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.diff --stage 2
```
