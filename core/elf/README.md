# elf

Read and build ELF files. Import with `use std elf;`.

[API guide](../../docs/api/elf.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Describe an object file | `elf.relocatable64`, `elf.parse`, `elf.header` |
| Plan a static image | `elf.executable64`, `elf.segments`, `elf.plan` |
| Inspect a static library | `elf.archive` |
| Name addresses in a crash report | `elf.symbol_map`, `elf.symbolize`, `elf.describe` |

## Source files

[`elf.rv`](elf.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.elf`](../../tests/contracts/stdlib/elf.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.elf --stage 2
```
