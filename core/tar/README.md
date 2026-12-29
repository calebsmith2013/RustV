# tar

Read and write tar archives in memory. Import with `use std tar;`.

[API guide](../../docs/api/tar.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Look up archive members | `tar.parse`, `tar.find`, `tar.read` |
| Create a tar archive in memory | `tar.directory`, `tar.file`, `tar.encode` |

## Source files

[`tar.rv`](tar.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.tar`](../../tests/contracts/stdlib/tar.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.tar --stage 2
```
