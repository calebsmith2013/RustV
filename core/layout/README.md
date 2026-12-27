# layout

Lay out a responsive view. Import with `use std layout;`.

[API guide](../../docs/api/layout.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Split a toolbar | `layout.inset`, `layout.fixed`, `layout.flex` |
| Place cards and tags | `layout.grid`, `layout.fit`, `layout.place` |
| Pick the topmost control | `layout.valid`, `layout.contains`, `layout.hit` |
| Scroll through a million records | `layout.scroll`, `layout.visible_rows`, `layout.row_at` |

## Source files

[`layout.rv`](layout.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.layout`](../../tests/contracts/stdlib/layout.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.layout --stage 2
```
