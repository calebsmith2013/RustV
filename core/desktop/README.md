# desktop

Render and control a desktop form. Import with `use std desktop;`.

[API guide](../../docs/api/desktop.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Save an offscreen preview | `desktop.snapshot` |
| Respond to virtual display events | `desktop.virtual`, `desktop.next`, `desktop.update` |
| Select a display at launch | `desktop.resume_virtual`, `desktop.open` |

## Source files

[`desktop.rv`](desktop.rv) [`desktop_messages.rv`](desktop_messages.rv)

The [SDK adapter](../../stdlib/modules/desktop/desktop.rv) links the implementation to the native runtime.

## Tests

[`stdlib.desktop`](../../tests/contracts/stdlib/desktop.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.desktop --stage 2
```
