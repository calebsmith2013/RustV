# error

Explain failures with error chains. Import with `use std error;`.

[API guide](../../docs/api/error.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Show a short message and its cause | `error.new`, `error.context`, `error.message` |
| Keep an error code and input position | `error.with_code`, `error.code`, `error.find_code` |
| Follow an error through a program | `error.capture`, `error.trace`, `error.here` |
| Cross a text error boundary | `error.explain`, `error.with_context`, `error.into_text` |
| Identify a system failure | `error.kind`, `error.os_code` |

## Source files

[`error.rv`](error.rv)

The [SDK adapter](../../stdlib/modules/error/error.rv) links the implementation to the native runtime.

## Tests

[`stdlib.error`](../../tests/contracts/stdlib/error.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.error --stage 2
```
