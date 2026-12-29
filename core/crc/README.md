# crc

Check data with cyclic redundancy checks. Import with `use std crc;`.

[API guide](../../docs/api/crc.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Combine checksums of successive chunks | `crc.checksum`, `crc.combine` |
| Check a framed message | `crc.append`, `crc.verify` |

## Source files

[`crc.rv`](crc.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.crc`](../../tests/contracts/stdlib/crc.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.crc --stage 2
```
