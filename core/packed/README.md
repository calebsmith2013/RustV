# packed

Share packed records with a kernel. Import with `use std packed;`.

[API guide](../../docs/api/packed.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Describe a record | `packed.parse`, `packed.name`, `packed.size` |
| Read and update named fields | `packed.read`, `packed.read_signed`, `packed.write` |
| Work with a single bit field | `packed.read_bits`, `packed.put_bits` |
| Generate typed helpers | `packed.emit` |
| Embed one record in another | `packed.parse_all`, `packed.emit_all` |

## Source files

[`packed.rv`](packed.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.packed`](../../tests/contracts/stdlib/packed.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.packed --stage 2
```
