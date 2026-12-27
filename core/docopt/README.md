# docopt

Parse command lines from a usage string. Import with `use std docopt;`.

[API guide](../../docs/api/docopt.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read flags and repeated operands | `docopt.parse`, `docopt.flag`, `docopt.count` |
| Look up an optional name | `docopt.value` |

## Source files

[`docopt.rv`](docopt.rv)

The [SDK adapter](../../stdlib/modules/docopt/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.docopt`](../../tests/contracts/stdlib/docopt.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.docopt --stage 2
```
