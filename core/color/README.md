# color

Build, compare and display palettes. Import with `use std color;`.

[API guide](../../docs/api/color.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Parse a swatch and describe it | `color.parse`, `color.hex`, `color.rgb` |
| Pack pixels for drawing | `color.from_rgb`, `color.from_rgba`, `color.packed` |
| Edit one coordinate | `color.components`, `color.make` |
| Check a label on translucent paint | `color.composite`, `color.text_color`, `color.contrast` |
| Vary lightness and saturation | `color.lighten`, `color.darken`, `color.saturate` |
| Explore related hues | `color.rotate`, `color.complement`, `color.simulate` |
| Sample a color ramp | `color.mix`, `color.gradient`, `color.sample` |
| Find a familiar color name | `color.named`, `color.nearest`, `color.distance` |
| Generate a distinct palette | `color.random`, `color.distinct` |
| Format terminal labels | `color.ansi_index`, `color.ansi`, `color.paint` |

## Source files

[`color.rv`](color.rv) [`color_distance.rv`](color_distance.rv) [`color_format.rv`](color_format.rv) [`color_gradient.rv`](color_gradient.rv) [`color_names.rv`](color_names.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/color/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.color`](../../tests/contracts/stdlib/color.rv) · [`stdlib.color_input`](../../tests/contracts/stdlib/color_input.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.color stdlib.color_input --stage 2
```
