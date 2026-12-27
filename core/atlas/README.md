# atlas

Pack a sprite atlas. Import with `use std atlas;`.

[API guide](../../docs/api/atlas.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Cut a source image | `atlas.cut`, `atlas.grid`, `atlas.split` |
| Pack and draw | `atlas.pack`, `atlas.balanced`, `atlas.size` |
| Save and load a sheet | `atlas.sheet`, `atlas.directory`, `atlas.open` |

## Source files

[`atlas.rv`](atlas.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.atlas`](../../tests/contracts/stdlib/atlas.rv) · [`stdlib.atlas_inputs`](../../tests/contracts/stdlib/atlas_inputs.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.atlas stdlib.atlas_inputs --stage 2
```
