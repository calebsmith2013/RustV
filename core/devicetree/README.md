# devicetree

Read and build devicetree blobs. Import with `use std devicetree;`.

[API guide](../../docs/api/devicetree.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Load a flattened tree | `devicetree.parse`, `devicetree.find`, `devicetree.property` |
| Locate board memory | `devicetree.memory`, `devicetree.regions` |

## Source files

[`devicetree.rv`](devicetree.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.devicetree`](../../tests/contracts/stdlib/devicetree.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.devicetree --stage 2
```
