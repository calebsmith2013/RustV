# multiboot

Read and build Multiboot2 boot information. Import with `use std multiboot;`.

[API guide](../../docs/api/multiboot.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect an image header | `multiboot.find_header` |
| Read boot information | `multiboot.parse`, `multiboot.memory_map`, `multiboot.modules` |

## Source files

[`multiboot.rv`](multiboot.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.multiboot`](../../tests/contracts/stdlib/multiboot.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.multiboot --stage 2
```
