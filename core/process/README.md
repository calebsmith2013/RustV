# process

Run programs and communicate with children. Import with `use std process;`.

[API guide](../../docs/api/process.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Choose how to capture output | `process.read_text`, `process.capture_command`, `process.run_inherited` |
| Run a fixed shell command | `process.shell_text` |
| Stream child diagnostics | `process.executable`, `process.start_program`, `process.start_self` |
| Exchange a line with a worker | `process.pipe_self`, `process.pipe_write`, `process.pipe_read` |
| Send a short job to the background | `process.background_self` |

## Source files

[`process.rv`](process.rv)

The [SDK adapter](../../stdlib/modules/command/process.rv) links the implementation to the native runtime.

## Tests

[`stdlib.process`](../../tests/contracts/stdlib/process.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.process --stage 2
```
