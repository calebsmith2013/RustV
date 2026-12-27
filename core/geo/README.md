# geo

Move a map and find a tile. Import with `use std geo;`.

[API guide](../../docs/api/geo.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Measure a great-circle distance | `geo.great_circle` |
| Keep a point under the cursor | `geo.bounds`, `geo.project`, `geo.unproject` |
| Locate the containing tile | `geo.tile`, `geo.tile_bounds` |

## Source files

[`geo.rv`](geo.rv)

The [shared SDK registry](../../stdlib/modules/shared_modules.rv) includes these transforms on native and compiled web targets.

## Tests

[`stdlib.geo`](../../tests/contracts/stdlib/geo.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.geo --stage 2
```
