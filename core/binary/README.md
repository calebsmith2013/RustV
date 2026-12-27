# binary

Read and write binary records. Import with `use std binary;`.

[API guide](../../docs/api/binary.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Read a packet | `binary.reader`, `binary.expect`, `binary.uint` |
| Decode a custom field | `binary.byte`, `binary.signed` |
| Limit a nested record | `binary.remaining`, `binary.skip`, `binary.take` |
| Write fixed and variable integers | `binary.pack_uint`, `binary.pack_varint`, `binary.pack_signed` |
| Locate a malformed value | `binary.Error` |
| Choose field types | `binary.u8_layout`, `binary.i8_layout`, `binary.u16_layout` |
| Describe a fixed record | `binary.bytes_layout`, `binary.pair_layout`, `binary.list_layout` |
| Feed chunks to a decoder | `binary.decoder`, `binary.frame_decoder`, `binary.feed` |

## Source files

[`binary.rv`](binary.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.binary`](../../tests/contracts/stdlib/binary.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.binary --stage 2
```
