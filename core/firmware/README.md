# firmware

Read and write device firmware. Import with `use std firmware;`.

[API guide](../../docs/api/firmware.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build an addressed image | `firmware.image`, `firmware.regions`, `firmware.entry` |
| Plan a flash update | `firmware.pages`, `firmware.changed_pages` |
| Exchange Intel HEX files | `firmware.ihex`, `firmware.read_ihex` |
| Exchange UF2 blocks | `firmware.uf2`, `firmware.read_uf2` |

## Source files

[`firmware.rv`](firmware.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.firmware`](../../tests/contracts/stdlib/firmware.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.firmware --stage 2
```
