# Image loading and transforms

[The raster API](../../../docs/api/raster.md) loads, converts and edits images using [the shared codec and filter implementations](../../../core/raster/README.md).

- [The adapter](adapter.rv) dispatches image work, applies host size limits and calls the [SDL bitmap routines](../sdl/README.md) for BMP.
- [The filter callbacks](filters.rv) lend checked pixel views to decoders and transforms, reserve output buffers and construct the resulting image. An edit runs on a copy so a failing operation leaves the original available.

The adapter limits WebAssembly images to 512 pixels on either edge. Native images may have up to 16,384 pixels on either edge and up to 67,108,864 pixels in total. Individual formats can impose tighter limits.

Run `make compiler build/rustv2` followed by `python3 tests/stages/raster_filters.py` and `python3 tests/stages/raster_png.py` from the repository root.

[Standard library adapters](../README.md)
