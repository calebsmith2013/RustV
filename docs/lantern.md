# Lantern core module

Declare `use lantern;` at the top of a native program to use the engine API. The module is compiled from RustV source in `core/`.

A record declaration such as
`struct Vec2(f32 x, f32 y);` defines a positional constructor and named
fields. A program using Lantern can construct `lantern.Vec2(3.0, 4.0)`
and pass it to `lantern.length`. The compiler checks field access and
distinguishes an application's records from the module's records even
when both declare identical fields.

## Textures and models

The native module supports P3 and P6 PPM textures with
8-bit channels. File I/O and decoding run on a worker. The image shares
immutable pixel storage across tasks. Build `ports/mud_road.rv` with
`build/rustv1 build ports/mud_road.rv -o build/mud_road` and run the
executable with the MrWane checkout as its working directory to sum all
packed RGBA pixels of the road texture.

Native `lantern.texture_load_png` reads single-image PNGs at every legal bit depth in
all five color formats, including Adam7 interlacing, palette and color-key transparency. It expands packed samples and retains the high byte of 16-bit samples. Its
bounded zlib/DEFLATE decoder is part of the Rust bootstrap runtime. Run
`python3 tests/png.py` for the native format and error-path checks, and
build `ports/texture.rv` to exercise the loader on MrWane's source texture.

Native Lantern programs can call `lantern.texture_encode_png(image)` for
encoded bytes or `lantern.texture_save_png(image, path)` to export a file.
The encoder writes 8-bit RGB or RGBA using stored DEFLATE blocks. Output
size is close to the raw pixel size. File export writes a temporary file in
the destination directory and renames it after the write succeeds.

Native Lantern can read dense FLOAT VEC3 position accessors from embedded
glTF 2.0 binary buffers. `ports/wire_spool.rv` loads one of MrWane's GLB
props and queries the last vertex of its first primitive. The decoder checks
buffer-view limits, offsets and stride before exposing a model. Run
`python3 tests/glb.py` with optional GLB paths to compare all position bytes
of the first primitive against an independent reader.

`lantern.model_triangle(asset, mesh, primitive, triangle)` resolves three
positions in source winding order. Native loading validates unsigned 8-, 16-
and 32-bit vertex indices against the position count. A primitive without an
index accessor uses consecutive vertices. `index_count` and `vertex_index`
expose the same element sequence for consumers that retain indexed geometry.

`lantern.model_uv` reads either of the first two texture-coordinate sets.
`lantern.model_color` returns RGBA vertex color. The importer handles
float and normalized unsigned integer channels and checks their counts
against the primitive's position count. Missing UVs default to zero and
missing color defaults to opaque white, matching Lantern's importer.

`lantern.model_base_texture(asset, mesh, primitive)` decodes the embedded PNG
assigned to a primitive's base-color material slot. `has_base_image` checks
whether the slot is present, and `base_uv_set` returns its texture-coordinate
set. The native wire-spool example loads geometry and its 2048 × 2048 albedo
texture through this path.
