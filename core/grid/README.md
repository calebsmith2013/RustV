# grid

Work with a rectangular grid. Import with `use std grid;`.

[API guide](../../docs/api/grid.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Give each seat a name | `grid.from_rows`, `grid.row`, `grid.column` |
| Find and light the lamps | `grid.find`, `grid.positions`, `grid.with_cells` |
| Move between coordinates and list indices | `grid.from_cells`, `grid.index`, `grid.cell` |
| Count neighboring tiles | `grid.filled`, `grid.neighbors4`, `grid.neighbors8` |
| Update a whole board at once | `grid.neighbor_counts`, `grid.zip_with` |
| Draw a continuous path | `grid.line` |
| Find a path around walls | `grid.routes_for`, `grid.distance`, `grid.next_step` |
| Share a destination | `grid.routes_to` |
| Paint a connected island | `grid.region`, `grid.flood_fill` |
| Count islands of each color | `grid.regions` |
| Copy a rectangular patch | `grid.crop`, `grid.paste` |
| Print a border with one stamp | `grid.trim`, `grid.flipped`, `grid.overlay` |
| Turn a tiny picture | `grid.generate`, `grid.map_indexed`, `grid.rotated` |

## Source files

[`grid.rv`](grid.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.grid`](../../tests/contracts/stdlib/grid.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.grid --stage 2
```
