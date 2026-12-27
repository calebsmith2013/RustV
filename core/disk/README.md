# disk

Read and build partitioned disks. Import with `use std disk;`.

[API guide](../../docs/api/disk.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build and inspect a small disk | `disk.build`, `disk.parse`, `disk.header` |
| Wrap a filesystem | `disk.efi_disk` |

## Source files

[`disk.rv`](disk.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.disk`](../../tests/contracts/stdlib/disk.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.disk --stage 2
```
