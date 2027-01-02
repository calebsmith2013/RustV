# raster

Decode, edit and encode images. Import with `use std raster;`.

[API guide](../../docs/api/raster.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Round-trip a tiny PNG | `raster.encode`, `raster.decode`, `raster.decode_as` |
| Crop and scale a region | `raster.crop`, `raster.resize`, `raster.replicate_rgba`, `raster.thumbnail` |
| Rotate, reflect and invert | `raster.rotate`, `raster.flip`, `raster.invert` |
| Make a two-color sprite | `raster.grayscale`, `raster.threshold`, `raster.tint` |
| Soften and layer a sprite | `raster.pixelate`, `raster.blur`, `raster.overlay` |
| Rasterize a vector drawing | `raster.decode_svg` |

## Source files

[`raster.rv`](raster.rv) [`raster_dds.rv`](raster_dds.rv) [`raster_farbfeld.rv`](raster_farbfeld.rv) [`raster_format.rv`](raster_format.rv) [`raster_gif.rv`](raster_gif.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/raster/README.md) links the implementation to the native runtime.

Codec folders include [avif](avif/README.md), [exr](exr/README.md), [jpeg](jpeg/README.md), [svg](svg/README.md), [tiff](tiff/README.md), [webp](webp/README.md).

## Tests

[`stdlib.raster`](../../tests/contracts/stdlib/raster.rv) · [`stdlib.raster_exr`](../../tests/contracts/stdlib/raster_exr.rv) · [`stdlib.raster_farbfeld`](../../tests/contracts/stdlib/raster_farbfeld.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.raster stdlib.raster_exr stdlib.raster_farbfeld --stage 2
```
