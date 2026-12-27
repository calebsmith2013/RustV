# terminal

Adapt output to the terminal. Import with `use std terminal;`.

[API guide](../../docs/api/terminal.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Print a status line with a fallback | `terminal.stdout_colors`, `terminal.stderr_colors`, `terminal.foreground` |
| Read individual keys in the alternate screen | `terminal.with_screen` |

## Source files

[`terminal.rv`](terminal.rv)

The [SDK adapter](../../stdlib/modules/terminal/terminal.rv) links the implementation to the native runtime.

## Tests

[`stdlib.terminal`](../../tests/contracts/stdlib/terminal.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.terminal --stage 2
```
