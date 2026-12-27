# RustV-SDL

LanternEngine draws the scene. SDL connects it to a window, the mouse, the audio device and the platform. The Linux Lantern SDK uses the direct [RustV-SDL](https://github.com/ktheindifferent/RustV-SDL) implementation and client bindings. A game uses `use lantern;` as usual. A developer using the installed SDK needs no extra crates or system SDL development package.

## Recolor a sprite

Open [Kingfisher Pond](index.html#play/kingfisher) and press Space or tap the canvas. Each look starts with the same 19 by 14 drawing. RustV-SDL picks the closest palette entry for each pixel and enlarges it. Lantern holds the three finished sprites, so changing the palette during play costs one list lookup.

Use `use std sdl;` in a command-line program, Lantern game or browser lesson. The module works in a core SDK with no window system. Try this small image in the playground.

```rustv playground id=sdl-sprite
use std sdl;

fn main() -> result<unit> {
    let pixels = [0xff812aff, 0xffcd57ff, 0x102541ff, 0];
    let tile = image_from_pixels(2, 2, pixels)?;
    let dusk = sdl.quantize(tile, [0, 0x281744ff, 0xee6381ff, 0xffedaaff])?;
    let bright = sdl.resize(dusk, 32, 32, "nearest")?;
    print(int_text(image_width(bright)));
    return ok(());
}
```

```text
32
```

To use the result on a Lantern frame, import `use lantern;` and turn it into a sprite with `lantern.sprite(bright)`.

| Call | Result |
| --- | --- |
| `sdl.resize(source, width, height, filter)` | A new image. Use `"nearest"` for pixel art and `"linear"` for smooth transitions. Linear sampling keeps full intermediate precision on every target. |
| `sdl.nine_slice(source, width, height, left, top, right, bottom)` | A resizable panel. Keep the corners at their original size and stretch the edges and center using nearest-neighbor sampling. |
| `sdl.rotate(source, degrees, filter)` | A new image turned clockwise about its center. Pass `"nearest"` or `"linear"`. |
| `sdl.flip(source, horizontal, vertical)` | An image with the selected axes reversed. The original image stays available. |
| `sdl.quantize(source, palette)` | An image with each pixel replaced by the nearest entry in a list of 1 through 256 RGBA colors. Include `0` to keep transparent black. |
| `sdl.closest(palette, rgba)` | The zero-based index of the nearest entry. Equal distances favor the first entry. |
| `sdl.pack(format, rgba)` and `sdl.unpack(format, pixel)` | Convert between `0xRRGGBBAA` and a packed pixel value. |

These calls return a result. Use `?` to pass errors to your caller. The playground supports images up to 512 by 512. The desktop limit is 16,384 pixels per side and 64 megapixels in total. For these image operations, colors include an alpha byte. Lantern drawing calls such as `lantern.circle` use `0xRRGGBB`.

## Pack a sprite into a few bytes

Open [Pocket Pixels](index.html#play/pocket) to draw and export a tile. Store a palette number for each pixel. Changing a palette then changes the drawing without touching the packed data. For example, a two-bit drawing can use transparent black plus three inks. A five-pixel row takes ten bits, so it needs two bytes. A second row always begins at the next byte.

```rustv playground id=indexed-row
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let layout = sdl.index_spec(2, "msb")?;
    let marks = hex"00010203010302010002";
    let tile = sdl.pack_indices(marks, 5, 2, layout)?;
    let inks = [0, 0x193650ff, 0x26a7c680, 0xffd087ff];
    let icon = sdl.indexed_image(tile, 5, 2, layout, inks)?;
    print(encoding.hex(tile));
    print(int_text(image_pixel(icon, 4, 1) & 255));
    return ok(());
}
```

```text
1b40e480
128
```

The first line reads `1b40e480`. The first four marks, `0 1 2 3`, fill the high bits first and form `00 01 10 11`. The next mark, `1`, starts a new byte with `01` followed by six zeros. Try `"lsb"` to get `e4011b02` instead. The last pixel still selects ink two, with alpha `128`.

| Call | What it does |
| --- | --- |
| `sdl.index_spec(bits, order)?` | Builds an `sdl.IndexSpec`. Choose 1, 2, 4 or 8 bits. Set `order` to `"msb"` for the high bits first or `"lsb"` for the low bits first. Both orders agree at 8 bits. |
| `sdl.index_bytes(width, height, spec)?` | Returns `ceil(width × bits / 8) × height`. Dimensions must be valid image dimensions. |
| `sdl.pack_indices(marks, width, height, spec)?` | Reads one byte per pixel and zeros the unused bits at each row end. An out-of-range index is an error. |
| `sdl.unpack_indices(tile, width, height, spec)?` | Reads exactly the expected packed length, ignores padding and returns one byte per pixel. |
| `sdl.indexed_image(tile, width, height, spec, palette)?` | Builds an image from RGBA colors written as `0xRRGGBBAA`. Supply at least one color and at most `2^bits`, including each index the tile uses. |
| `sdl.encode_indexed(image, spec, palette)?` | Finds the closest palette entry for each RGBA pixel, including alpha, then packs its index. Equal distances select the earlier color. |

Use [`lantern.indexed_sprite`](lantern.md#load-a-packed-sprite) to draw a tile directly. When storing a tile in a file, keep its dimensions, depth, bit order and palette alongside it. The packed bytes contain only indices. Playground byte buffers are limited to 128 KiB and image edges to 512 pixels.

## Keep a transparent bitmap

[Aurora Post](index.html#play/aurora) uses a BMP to make a six-piece puzzle. Swap two strips, then try a picture of your own in [the postcard tutorial](lantern-assets.md#restore-the-picture-in-aurora-post).

Use `raster.decode(bytes)?` to read an image file by its header. If you already know its type, `raster.decode_as(bytes, "bmp")?` checks that choice. For raw rows with no file header, use [`sdl.decode_pixels`](#convert-raw-pixels).

```rustv playground id=bmp
use std raster;
use std encoding;

fn main() -> result<unit> {
    let pair = image_from_pixels(2, 1, [0xfbc241ff, 0x17899900])?;
    let file = raster.encode(pair, "bmp")?;
    print(encoding.hex(file[0..2]));
    let restored = raster.decode(file)?;
    print(encoding.hex(image_bytes(restored)));
    return ok(());
}
```

```text
424d
fbc241ff17899900
```

The first two bytes are `424d`, the letters BM. The second line is `fbc241ff17899900`. The gold pixel is opaque. The second pixel keeps its turquoise color under an alpha of zero. Change the first pixel to `0xfbc24100` and both will stay transparent.

The writer uses a 32-bit V5 header with explicit red, green, blue and alpha masks. Older 32-bit BMPs without masks sometimes leave the entire alpha channel blank. RustV reads that case as opaque. A nonzero alpha anywhere in the image makes the whole channel significant.

The RustV-SDL reader also accepts packed palettes, RLE4 and RLE8 runs, bottom-up rows, uncompressed top-down rows and supported RGB bit masks. It normalizes the result to an ordinary top-down `image`. Lantern can [load a sprite directly](lantern-assets.md#load-files-at-startup) from a BMP, PNG or QOI file.

## Convert raw pixels

[Salt Flats](index.html#play/salt) shows the same 96 by 72 sunset in two layouts. Try `"rgb332"` for one byte per pixel and `"rgb565"` for two. Look at the sky where neighboring colors fall into the same band.

Use `sdl.pixel_spec(format, space)?` to describe tightly packed rows, starting at the top left. The `sdl.PixelSpec` record has `format` and `space` fields. Every call checks the fields again. Here two pixels arrive in blue, green, red order. The output shows how many bytes the working copy uses and the first red value.

```rustv playground id=scan
use std sdl;

fn main() -> result<unit> {
    let camera = sdl.pixel_spec("bgr24", "srgb")?;
    let working = sdl.pixel_spec("rgba64_float", "linear")?;
    let scan = hex"0000ffff0000";
    let pixels = sdl.convert_pixels(scan, 2, 1, camera, working)?;
    let strip = sdl.decode_pixels(pixels, 2, 1, working)?;
    print(int_text(sdl.pixel_bytes(2, 1, working)?));
    print(int_text(image_pixel(strip, 0, 0) >> 24));
    if sdl.encode_pixels(strip, camera)? != scan { return err("color changed"); }
    return ok(());
}
```

```text
16
255
```

* `sdl.pixel_bytes(width, height, spec)?` gives the exact byte count. For padded input, [pack the rows](#read-padded-rows) before decoding.
* `sdl.encode_pixels(image, spec)?` turns an sRGB image into raw bytes. `sdl.decode_pixels(data, width, height, spec)?` makes a new 8-bit sRGB image.
* `sdl.convert_pixels(data, width, height, from, to)?` keeps floating-point values in the conversion pipeline. Converting a buffer to its own format and space preserves every bit.
* `"srgb"` works for most sprites and photos. `"linear"` uses linear light with the same primaries. `"hdr10"` uses BT.2020 primaries and the PQ curve with SDR white at 203 nits. These are raw RGB samples. A Lantern window still displays an 8-bit image.
* Formats with no alpha channel drop opacity on write and give fully opaque pixels on read. Color conversion leaves alpha on a linear scale.

| Storage | Names |
| --- | --- |
| Byte order in memory | `rgb24`, `bgr24`, `rgba32`, `bgra32`, `argb32`, `abgr32` |
| 8 or 16-bit word | `rgb332`, `rgb565`, `bgr565`, `xrgb4444`, `xbgr4444`, `argb4444`, `rgba4444`, `abgr4444`, `bgra4444`, `xrgb1555`, `xbgr1555`, `argb1555`, `abgr1555`, `rgba5551`, `bgra5551` |
| 32-bit word | `xrgb8888`, `rgbx8888`, `xbgr8888`, `bgrx8888`, `argb8888`, `rgba8888`, `abgr8888`, `bgra8888`, `xrgb2101010`, `xbgr2101010`, `argb2101010`, `abgr2101010` |
| 16-bit unsigned channels | `rgb48`, `bgr48`, `rgba64`, `bgra64`, `argb64`, `abgr64` |
| 16-bit floats | `rgb48_float`, `bgr48_float`, `rgba64_float`, `bgra64_float`, `argb64_float`, `abgr64_float` |
| 32-bit floats | `rgb96_float`, `bgr96_float`, `rgba128_float`, `bgra128_float`, `argb128_float`, `abgr128_float` |

Packed words and multi-byte channels use the target’s byte order. For red, green, blue and alpha bytes in that exact sequence, use `rgba32`. On little-endian targets this is the same storage as `abgr8888`. `sdl.pack` and `sdl.unpack` accept RGB layouts up to four bytes per pixel. Their inputs and outputs are integers. For example, `sdl.pack("rgb565", 0xff0000ff)?` gives `0xf800`.

The desktop limit is 256 MiB per raw buffer, within the image dimensions above. WebAssembly images can have up to 512 pixels per side. In the interactive playground, each raw byte buffer can hold up to 128 KiB. The printed size excludes headers and row padding.

## Read padded rows

A camera or renderer can leave extra bytes after each row. The **pitch** is the distance in bytes from one row’s start to the next. For two RGB pixels, each row needs six bytes. A pitch of eight leaves two bytes to skip.

```rustv playground id=padded
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let camera = sdl.pixel_spec("rgb24", "srgb")?;
    // Red and green, two padding bytes, then blue and white.
    let wire = hex"ff000000ff00eeee0000ffffffff";
    let image = sdl.pack_rows(wire, 2, 2, 8, camera)?;
    let corner = sdl.rect(1.0, 1.0, 1, 1);
    let gold = sdl.update_pixels(image, 2, 2, camera, corner, hex"ffc344", 0)?;
    print(int_text(sdl.pixel_pitch(2, camera)?));
    print(encoding.hex(gold));
    return ok(());
}
```

```text
6
ff000000ff000000ffffc344
```

The first line is `6`. The second is `ff000000ff000000ffffc344`. Notice that `eeee` is gone and only the white pixel became gold. To display the result, use `sdl.decode_pixels(gold, 2, 2, camera)?`.

* `sdl.pixel_pitch(width, spec)?` returns the smallest legal first-row pitch. Packed 4:2:2 formats need a complete pair even for one pixel. For planar formats this is the pitch of the brightness plane.
* `sdl.pack_rows(data, width, height, pitch, spec)?` returns tightly packed bytes. The last row needs only the active pixels. A pitch of zero means the input is already tightly packed.
* `sdl.update_pixels(base, width, height, spec, area, patch, pitch)?` returns a new buffer. The base is tightly packed. Supply the patch starting at its own top left, with its own pitch and the same pixel format. The rectangle uses whole pixels and must fit entirely inside the image.

### Update a video tile

For [video formats](#choose-a-video-layout), put all the rows of the brightness plane first, including their padding. For IYUV and YV12, each color plane uses half the pitch rounded up. NV12 and NV21 interleave both colors, so double that half pitch. P010 uses an even pitch in bytes. Each color row takes the larger of that pitch and four bytes per pair of pixels.

Align tiles to even columns for 4:2:2 and to even rows and columns for 4:2:0. If a tile crosses a shared color group, the last sample extends into any extra group at the edge. A neighboring pixel can change color even though its brightness stays the same.

## Send a video frame

[Try Signal Reef](index.html#play/reef). Both screens receive the same 11,232 bytes. The screen on the left reads the two color channels as U then V. The receiver on the right reads them as V then U. In `main`, change the receiver from `"nv21"` to `"nv12"` and press **Run**. The light turns green when both decoded images match.

![Signal Reef shows the same orange fish on two screens, with blue fins on the screen that swaps the color channels](assets/signal-reef.png)

A video frame stores brightness (Y, or luma) separately from color differences (U and V, or chroma). In NV12 a block of four pixels has four brightness values and a single pair of color values. An opaque 104 × 72 image needs 29,952 bytes as RGBA. NV12 keeps 7,488 luma bytes and 3,744 chroma bytes. A sharp color boundary may soften. Paint a background before encoding if your image contains transparency.

Use `sdl.convert_pixels` to rearrange samples for a receiver that expects a different order. Changing the label alone gives the receiver the wrong colors. This example turns NV12 into NV21 without passing through RGB.

```rustv playground id=video-order
use std sdl;

fn main() -> result<unit> {
    let source = sdl.pixel_spec("nv12", "bt601")?;
    let target = sdl.pixel_spec("nv21", "bt601")?;
    // The first three bytes are brightness. The final four are two UV pairs.
    let row = hex"10203040506070";
    let sent = sdl.convert_pixels(row, 3, 1, source, target)?;
    if sent != hex"10203050407060" { return err("wrong color order"); }
    print(int_text(sdl.pixel_bytes(3, 1, target)?));
    return ok(());
}
```

```text
7
```

### Choose a video layout

| Format | Sample order | Color samples |
| --- | --- | --- |
| `iyuv`, `yv12` | Y plane followed by separate U and V planes. YV12 puts V first. | One pair per 2 × 2 pixels |
| `nv12`, `nv21` | Y plane followed by interleaved UV or VU | One pair per 2 × 2 pixels |
| `yuy2`, `uyvy`, `yvyu` | Four bytes in YUYV, UYVY or YVYU order | One pair per two horizontal pixels |
| `p010` | Ten significant bits in the high end of each native 16-bit word. Y first, then interleaved UV. | One pair per 2 × 2 pixels |

Keep the original width and height, even for an odd number of pixels. A final partial block needs its own color pair. The packed formats duplicate the last luma value when encoding an odd width. Use `sdl.pixel_bytes` to get the exact size and remove any extra stride padding from each plane before decoding.

* Choose `"bt601"` or `"bt709"` for limited range and `"bt601_full"` or `"bt709_full"` for full range. These matrices operate on sRGB samples in the SDK. Use `"bt2020_full"` for the full-range HDR10 path, typically with `"p010"`. Get the matrix and range from your source. A format name by itself cannot tell you either one.
* Within the same color space RustV moves samples directly. Moving from packed rows to 2 × 2 blocks averages the color samples from neighboring rows. Converting between eight and ten bits keeps the eight high bits aligned. Changing color space goes through an RGB intermediate in strips of up to 16 rows.
* These functions handle one uncompressed frame. A camera, a compressed video decoder or your own generator supplies the bytes. Use `lantern.sprite(sdl.decode_pixels(data, width, height, spec)?)` to draw the result.

## Rotate an image

Turn a strip of three colors into a column. The leftmost color moves to the top. Change `90.0` to `180.0` and check the width and height again. [Air Mail](index.html#play/mail) uses rotation to turn a mill and steer a plane.

```rustv playground id=sdl-turn
use std sdl;

fn main() -> result<unit> {
    let row = image_from_pixels(3, 1, [0xff812aff, 0xffcd57ff, 0x102541ff])?;
    let column = sdl.rotate(row, 90.0, "nearest")?;
    print(int_text(image_width(column)));
    print(int_text(image_height(column)));
    return ok(());
}
```

```text
1
3
```

Use a finite `f32` angle in degrees. Quarter turns copy pixels exactly, even with `"linear"`. At other angles SDL fits a new rectangle around the rotated pixel centers. A corner outside the source stays transparent. Nearest sampling gives hard edges. Linear sampling blends four neighboring pixels, so a sample that would need a pixel past an edge stays transparent too. Leave a transparent border around small drawings before smoothing them, especially one-pixel strokes.

Both the input and the rotated bounds must fit the image limits. The playground and compiled web games accept 512 pixels per side. Native calls accept 16,384 pixels per side and 67,108,864 pixels in total. For a moving sprite use [Lantern's drawing helpers](lantern.md#draw-and-animate-sprites).

## Paint a surface

Open [Lightkeeper](index.html#play/lightkeeper) to draw a seaside postcard. Switch the lighthouse beam from `"add"` to `"none"` and see how it covers the stars. The program creates an image in memory, then lets Lantern scale it up.

Use `sdl.surface(width, height, rgba)?` to start with a single color. The last byte of `0xRRGGBBAA` is opacity. Use `0` for transparent black and `0x000000ff` for opaque black. Each drawing call returns a new image. Keep the original to draw a second variation.

```rustv playground id=light-stamp
use std sdl;

fn main() -> result<unit> {
    let sky = sdl.surface(16, 12, 0x000000ff)?;
    let beam = [sdl.point(-3.0, 4.0), sdl.point(8.0, 4.0), sdl.point(8.0, 9.0)];
    let lit = sdl.draw_lines(sky, beam, 0xff000080, "blend")?;
    let tower = sdl.fill_rects(lit, [sdl.rect(7.0, 6.0, 3, 6)], 0xffffffff, "none")?;
    let stamp = sdl.draw_points(tower, [sdl.point(8.0, 4.0)], 0x002000ff, "add")?;
    print(int_text(image_pixel(stamp, 8, 4) >> 24));
    print(int_text(image_pixel(sky, 8, 4) >> 24));
    return ok(());
}
```

```text
128
0
```

Both segments meet at the same corner, which receives one coat of red. The second number is zero because the original sky is still black.

| Operation | Coverage |
| --- | --- |
| `sdl.draw_points(image, points, rgba, mode)?` | One pixel per `sdl.Point`. Repeated positions accumulate color. |
| `sdl.draw_lines(image, points, rgba, mode)?` | One continuous, one-pixel-wide strip. Supply at least two points. Repeat the first at the end to close the path. |
| `sdl.fill_rects(image, rects, rgba, mode)?` | Each `sdl.Rect` starts at the top left. Width and height count pixels. A zero extent covers nothing. Overlapping boxes paint in order. |

Create a point with `sdl.point(x, y)` or a rectangle with `sdl.rect(x, y, width, height)`. Positions are finite `f32` values from −16384 through 16384. They round to the nearest pixel with ties away from zero. Width and height are `int` values up to 16384. All three calls clip to the image.

| Mode | Effect |
| --- | --- |
| `"none"` | Replace all four channels. Useful for erasing and for making a sprite with transparent edges. |
| `"blend"` | Apply source opacity and fade the destination by the remaining opacity. |
| `"add"` | Add source light scaled by opacity. Channels stop at 255. |
| `"mod"` | Multiply each destination color channel by the corresponding source channel divided by 255. |
| `"mul"` | Combine modulation with a share of the destination based on the remaining opacity. |
| `"blend-premultiplied"` and `"add-premultiplied"` | The source RGB bytes already include opacity. For half red use `0x80000080`. |

Additive and multiplicative modes keep destination alpha. For a glow, start with an opaque background. Each batch accepts up to 4096 items. The [RustV adapter](../core/sdl/ink.rv) checks the whole batch first. It counts clipped pixels for points and rectangles and the inclusive length of each clipped segment for lines. A shared endpoint can count toward two segments. The limit per call is 2,097,152 on the web and 67,108,864 on desktop.

## Copy part of an image

A blit copies pixels from one image to another. Here the source has three pixels in a row. Drawing a six-pixel row at `x = -2` moves the first two samples outside the picture. The leftmost pixel on the page comes from the green part of the strip. The second draw uses just that part, tinted to half brightness.

```rustv playground id=two-rows
use std sdl;

fn main() -> result<unit> {
    let strip = image_from_pixels(3, 1, [0xff0000ff, 0x00ff00ff, 0x0000ffff])?;
    let paper = sdl.surface(4, 2, 0x12294aff)?;
    let top = sdl.blit(paper, strip, sdl.rect(-2.0, 0.0, 6, 1), 0xffffffff, "none")?;
    let middle = sdl.rect(1.0, 0.0, 1, 1);
    let pair = sdl.blit_region(top, strip, middle, sdl.rect(0.0, 1.0, 4, 1), 0xff80ffff, "blend")?;
    print(int_text((image_pixel(pair, 0, 0) >> 16) & 255));
    print(int_text((image_pixel(pair, 0, 1) >> 16) & 255));
    return ok(());
}
```

```text
255
128
```

Both calls return a new image. `paper` and `strip` remain available. The tint multiplies red, green, blue and alpha separately before applying the [blend mode](#paint-a-surface). With `"none"`, transparent pixels replace the old pixels too.

Positions round to the nearest integer with ties away from zero. Each position must be finite and within ±16384 pixels. Width and height are each 1 to 16384. The crop must fit entirely inside the source. RustV-SDL scales with nearest-neighbor sampling and clips at the canvas edge, keeping the same samples you would see in a full draw. An entirely hidden target leaves the image unchanged.

For animation, put the art into a [Lantern sprite sheet](lantern.md#tint-a-sprite-sheet) once. A frame draw transfers just the selected crop and the part of the frame it can reach.

## Draw textured triangles

A vertex stores a screen point, a point on the source image and a tint. Try a white texture to see just the interpolated colors. The program reads the alpha byte at two points, first inside the triangle and then outside it.

```rustv playground id=paint-face
use std sdl;

fn main() -> result<unit> {
    let paper = sdl.surface(32, 32, 0)?;
    let white = sdl.surface(1, 1, 0xffffffff)?;
    let a = sdl.vertex(0.0, 0.0, 0.0, 0.0, 0xff0000ff);
    let b = sdl.vertex(32.0, 0.0, 1.0, 0.0, 0x00ff00ff);
    let c = sdl.vertex(0.0, 32.0, 0.0, 1.0, 0x0000ffff);
    let page = sdl.geometry(paper, white, [a, b, c], [0, 1, 2])?;
    print(int_text(image_pixel(page, 1, 1) & 255));
    print(int_text(image_pixel(page, 30, 30) & 255));
    return ok(());
}
```

```text
255
0
```

`sdl.vertex(x, y, u, v, rgba)` returns an `sdl.Vertex` with those five fields. The first four are `f32` values. The tint is an `int` packed as `0xRRGGBBAA`. White at full opacity keeps the original colors. Coordinates use pixels on the canvas, rounded to the nearest integer. The source uses normalized texture coordinates and nearest-neighbor sampling. The right and bottom edges clamp to the last texel.

`sdl.geometry(canvas, source, vertices, indices)?` returns a new image. The two inputs stay unchanged. Each triple of indices describes one triangle in either winding order. The draw skips zero-area faces. Reusing a vertex lets two triangles move together. For an animated example see [Sky Carp](index.html#play/carp).

| Input | Accepted values |
| --- | --- |
| Screen position | Finite values from −16,384 to 16,384 on each axis. The canvas clips the result. |
| Texture position | Finite values from 0 to 1 on both axes. |
| Vertices | 3 through 4,096 points. |
| Indices | Up to 12,288 valid indices in triples. An empty list uses consecutive triples and requires a multiple of three vertices. |
| Work per call | Sum of the clipped bounding box areas, up to 2,097,152 pixels in a browser or 67,108,864 on desktop. |

The entire batch is checked before drawing. [RustV-SDL](../stdlib/sdl/src/triangle.rv) computes edge coverage and weights. [RustV's mesh code](../core/sdl/mesh.rv) uses these weights for texture sampling, tint and opacity.

## Map a controller

A game can display the right button name without changing its control scheme. Use physical positions for gameplay. Pass a model and position to `sdl.gamepad_label` when you draw a prompt. For example, the south button reads A on an Xbox controller, B on a Switch Pro controller and Cross on a PlayStation controller.

Try a shared brake and throttle axis in the playground. Push the axis from its minimum to its maximum by changing `raw` from `-32768i64` to `32767i64`.

```rustv playground id=split-trigger
use std sdl;

fn main() -> result<unit> {
    let raw = -32768i64;
    let brake = sdl.gamepad_value("LeftTrigger", "-a2", raw)?;
    let gas = sdl.gamepad_value("RightTrigger", "+a2", raw)?;
    print(sdl.gamepad_label("ps5", "South")?);
    print(i64_text(brake));
    print(i64_text(gas));
    return ok(());
}
```

```text
Cross
32767
0
```

The brake starts at full strength. At the other extreme the brake reads zero and the throttle reads 32767. At the center both are zero.

| Setting | Accepted values |
| --- | --- |
| Model | `standard`, `xbox360`, `xboxone`, `ps3`, `ps4`, `ps5`, `switchpro`, `joyconleft`, `joyconright`, `joyconpair`, `gamecube` and `unknown` |
| Position | `South`, `East`, `West` and `North`. SDL's mapping names `a`, `b`, `x` and `y` refer to those positions in order. |
| Destination | A face position, an SDL button name such as `dpup` or `start`, or an axis such as `LeftX`, `LeftY`, `RightX`, `RightY`, `LeftTrigger` or `RightTrigger`. Prefix a stick with `+` or `-` to drive just one side. |
| Physical input | `a0` reads an axis, `a0~` reverses it and `+a0` selects the positive half. `b3` reads a button. `h0.8` tests the left bit of hat zero. Up, right, down and left are bits 1, 2, 4 and 8. |
| Raw sample | Supply an `i64` in −32768 through 32767 for an axis, 0 or 1 for a button or 0 through 15 for a hat. |

`sdl.gamepad_value` returns one mapped sample using SDL's polling rules. Buttons return 0 or 1. Axes use signed 16-bit values and triggers start at zero. Both functions return a result and leave attached devices alone. For live inputs use [Lantern's controller helpers](lantern.md#steer-with-any-input).

## Reproduce a random sequence

Use `sdl.roll(state, limit)?` for a deterministic integer below `limit`. A limit must be between 1 and 2,147,483,647. A seed of zero is valid. Keep the new state to continue the sequence.

```rustv playground id=sdl-dice
use std sdl;

fn main() -> result<unit> {
    let mut state = 42;
    for i in 0..3 {
        let die = sdl.roll(state, 6)?;
        print(int_text(die.value + 1));
        state = die.state;
    }
    return ok(());
}
```

```text
1
5
1
```

Use the same seed when replaying a level with procedurally placed objects.

## Connect a date to a timer

[Time a recording across midnight](index.html#play/midnight). At 48,000 Hz one second holds 48,000 sample frames, whether the sound has one channel or two. Convert a frame count to elapsed nanoseconds with `sdl.ticks_ns`. A timestamp adds an origin to that duration.

```rustv playground id=utc-filetime
use std sdl;

fn main() -> result<unit> {
    let mut clock = sdl.date(1970i64, 1, 1)?;
    clock.hour = 5;
    clock.minute = 45;
    clock.utc_offset = 20700i64;
    let instant = sdl.timestamp(clock)?;
    print(i64_text(instant));
    print(int_text(sdl.to_filetime(instant)));
    let prior = sdl.utc(-1i64);
    print(int_text(prior.nanosecond));
    print(int_text(sdl.day_info(prior)?.weekday));
    return ok(());
}
```

```text
0
116444736000000000
999999999
3
```

Here 05:45 with an offset of 20,700 seconds east of UTC lands on the Unix epoch. The Windows timestamp is `116444736000000000`. One nanosecond before the Unix epoch is Wednesday, December 31, 1969 at 23:59:59.999999999 UTC. Wednesday has weekday 3.

| Call | Meaning |
| --- | --- |
| `sdl.date(year, month, day)?` | Create a `sdl.DateTime` at midnight UTC. Use an `i64` year within the signed 32-bit range. Month and day start at 1. |
| `sdl.day_info(date)?` | Read `days_since_epoch`, `days_in_month`, `weekday` and `day_of_year` for the written date. Sunday and January 1 have index zero. |
| `sdl.timestamp(date)?` | Apply `utc_offset` in seconds east of UTC. Return signed nanoseconds since January 1, 1970. An invalid field or out-of-range instant returns an error. |
| `sdl.utc(nanos)` | Split a signed timestamp into UTC fields. The `nanosecond` field is always between 0 and 999,999,999. |
| `sdl.to_filetime(nanos)` and `sdl.from_filetime(ticks)` | Convert to and from 100 ns intervals since 1601. Fractions smaller than one tick truncate toward zero. Windows dates outside SDL's range clamp to the closest representable 100 ns unit. |
| `sdl.ticks_ns(start, now, frequency)?` and `sdl.ticks_ms(start, now, frequency)?` | Scale an unsigned 64-bit counter difference to whole nanoseconds or milliseconds. Frequencies range from 1 to 4,294,967,295 Hz. Both counters and results wrap at 64 bits. |

Set `hour` from 0 to 23, `minute` from 0 to 59 and `second` from 0 to 60. As in SDL, 60 advances into the next minute. Use the offset in effect at the recorded instant. These operations work without a system clock or timezone database in the browser.

## Give a game a save file

Open [Save a checkpoint](index.html#play/checkpoint) and run the program. Select **Save checkpoint.bin** to keep a copy. Change the score and compare the two bytes that encode it. On desktop, `write_bytes` writes the file immediately and replaces an existing file with that name.

A stream remembers the position of the next byte. You can write a placeholder for the length, finish the record and go back to fill it in. This example writes a signed offset and a score after a four-byte header.

```rustv playground id=save-slot
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let slot = sdl.writer();
    sdl.write_bytes(slot, b"RV")?;
    sdl.write_uint(slot, "u16le", 0)?;
    sdl.write_int(slot, "i8", -3i64)?;
    sdl.write_uint(slot, "u16be", 500)?;

    let size = sdl.stream_size(slot);
    sdl.seek(slot, 2i64, "start")?;
    sdl.write_uint(slot, "u16le", size - 4)?;
    let data = sdl.contents(slot);
    print(encoding.hex(data));

    let save = sdl.memory(data, "read")?;
    if sdl.read_exact(save, 2)? != b"RV" { return err("Unknown file"); }
    let count = sdl.read_uint(save, "u16le")?;
    if count != sdl.stream_size(save) - sdl.tell(save) { return err("Wrong length"); }
    print(i64_text(sdl.read_int(save, "i8")?));
    print(int_text(sdl.read_uint(save, "u16be")?));
    return ok(());
}
```

```text
52560300fd01f4
-3
500
```

The first two bytes spell `RV`. The next two, `03 00`, say that three bytes follow. The last two, `01 f4`, store the score high byte first.

### Pick a stream

| Call | Behavior |
| --- | --- |
| `sdl.writer()` | Start an empty file that grows on writes. |
| `sdl.memory(data, "read")?` | Read a private copy of the bytes. Writes return an error. |
| `sdl.memory(data, "fixed")?` | Overwrite existing bytes. A raw write can stop at the end. |
| `sdl.memory(data, "grow")?` | Overwrite and extend. Use `sdl.seek(file, 0i64, "end")?` to append. |

Every file starts at byte zero. Passing a `sdl.Stream` to a function shares its cursor. For an independent reader, call `sdl.memory(sdl.contents(file), "read")?`. A snapshot contains the full file and stays unchanged after later writes.

- `sdl.tell(file)` gives the next position. `sdl.stream_size(file)` gives the number of bytes stored.
- `sdl.seek(file, offset, origin)?` moves relative to `"start"`, `"current"` or `"end"` and returns the new position. A seek stops at the nearest end of the file.
- `sdl.read_bytes(file, n)` returns up to `n` bytes. An empty buffer signals the end when `n` is positive. `sdl.read_exact(file, n)?` requires all `n` bytes.
- `sdl.write_bytes(file, data)?` returns the number written. Check it when using a fixed buffer. This call only updates the stream. Use `write_bytes("save.bin", sdl.contents(file))` to save the snapshot.

### Choose the byte order

| Value | Read and write calls | Formats |
| --- | --- | --- |
| `int` | `sdl.read_uint` and `sdl.write_uint` | `u8`, `u16le`, `u16be`, `u32le`, `u32be`, `u64le`, `u64be` |
| `i64` | `sdl.read_int` and `sdl.write_int` | `i8`, `i16le`, `i16be`, `i32le`, `i32be`, `i64le`, `i64be` |

Use `le` for the low byte first and `be` for the high byte first. Integer transfers and exact reads leave the cursor and data unchanged if a value is out of range or the complete transfer cannot fit. All 64 bits survive a browser round trip.

A stream holds up to 32 MiB on desktop, 8 MiB in a compiled web game and 128 KiB in the playground. Web programs share a 24 MiB budget for stream storage, including spare capacity.

## Read and write a WAV recording

Use `sdl.load_wav(file)?` to decode WAV bytes without opening an audio device. Use `sdl.save_wav(samples, spec)?` to make a complete WAV file in memory. This example records three sample frames and reads them back.

```rustv playground id=wave-file
use std sdl;

fn main() -> result<unit> {
    let mic = sdl.audio_spec("u8", 1, 8000)?;
    let file = sdl.save_wav(hex"0080ff", mic)?;
    let wave = sdl.load_wav(file)?;
    print(wave.encoding + " / " + wave.spec.format);
    print(int_text(wave.frames) + " frames");
    return ok(());
}
```

```text
pcm / u8
3 frames
```

The file has an alignment byte after the samples. It belongs to the container and stays out of `wave.samples`.

An `sdl.Wave` separates the original file description from the samples you can use.

| Field | Meaning |
| --- | --- |
| `encoding` | Source codec, one of `pcm`, `float`, `alaw`, `mulaw`, `ms-adpcm` or `ima-adpcm`. |
| `bits` | Source bits per sample. Packed 24-bit PCM and 4-bit ADPCM expand when decoded. |
| `spec` | The `sdl.AudioSpec` for the decoded samples, including format, channels and sample rate. |
| `frames` | Number of complete sample frames. |
| `samples` | Interleaved bytes ready for `sdl.convert_audio` or `sdl.mix`. |

The loader follows SDL’s default WAV rules, including dropping an incomplete final block. It supports the same channels and rates as the converter. For a game, [load a sound in Lantern](lantern-music.md#bring-a-recording) to check the whole asset before playback.

The writer saves PCM or IEEE float samples. It preserves frame order, converts signed 8-bit input to unsigned, changes big-endian words to little-endian and records SDL’s default speaker layout for more than two channels. A compressed file becomes a PCM recording when you save its decoded samples. File and sample buffers use the same size limits as the audio converter.

## Convert recorded audio

If you have a WAV file and want to play it, start with [Lantern sound](lantern-music.md#bring-a-recording). Use `sdl.convert_audio` when you have raw samples and need control over their representation. This example turns eight unsigned mono samples into sixteen stereo frames.

```rustv playground id=convert
use std sdl;

fn main() -> result<unit> {
    let samples = hex"004080c0ff808080";
    let from = sdl.audio_spec("u8", 1, 22050)?;
    let to = sdl.audio_spec("f32le", 2, 44100)?;
    let stereo = sdl.convert_audio(samples, from, to)?;
    print(int_text(sdl.audio_frames(stereo, to)?));
    return ok(());
}
```

```text
16
```

An `sdl.AudioSpec` has `format`, `channels` and `rate` fields. The format sets the size of one sample. A frame has one sample per channel in SDL order. A stereo buffer alternates left and right. Give `sdl.audio_frames` a whole number of frames or it returns an error.

* Choose one of the eight formats below, 1 to 8 channels and 8,000 to 192,000 samples per second per channel.
* Use one `sdl.convert_audio` call for a complete clip. For multiple blocks, share a stream so each cut keeps the surrounding samples.
* Input and output buffers each have a limit of 32 MiB on desktop, 8 MiB in a compiled web game and 128 KiB in the playground.

## Convert a recording in blocks

[Send a sound across the harbor](index.html#play/harbor) takes the ferry horn from 22,050 to 32,000 Hz. It reads small pieces of the original file, then puts the call on the left and the reply on the right. Save the WAV and try the challenge with headphones.

Create one `sdl.AudioStream` per recording. Feed it whole sample frames in order. Collect every byte returned by `sdl.push_audio`, including the first small block, then call `sdl.finish_audio` to get the end.

```rustv playground id=audio-blocks
use std sdl;

fn main() -> result<unit> {
    let mic = sdl.audio_spec("u8", 1, 22050)?;
    let speakers = sdl.audio_spec("s16le", 2, 44100)?;
    let stream = sdl.audio_stream(mic, speakers)?;
    let early = sdl.push_audio(stream, hex"004080")?;
    let ready = sdl.push_audio(stream, hex"c0ff808080")?;
    let end = sdl.finish_audio(stream)?;
    print(int_text(sdl.audio_frames(early, speakers)?));
    print(int_text(sdl.audio_frames(ready, speakers)?));
    print(int_text(sdl.audio_frames(end, speakers)?));
    return ok(());
}
```

```text
0
2
14
```

The filter needs samples on both sides of each output position, so the first call can return empty bytes. When the rates match, every block is ready immediately. The [RustV converter](../stdlib/sdl/src/audio_stream.rv) keeps at most 13 input frames between calls, even during a long recording.

* Copies of a stream share its position. Submit blocks in order through one handle. Use a separate stream for each independent recording.
* Finishing resets the stream. A second finish returns empty bytes. An incomplete frame or oversized output returns an error and leaves the previous position intact. Split a large input at a frame boundary and retry.
* The byte limits above apply to each input and output block. The limit also applies to a recording you assemble with `sdl.writer()`. For a long track, send each output block to its destination as it arrives.

### Pick a speaker

`sdl.remap_audio(samples, spec, channels)?` reads one signed `i64` per output channel. A nonnegative index selects an input channel, starting at zero. Use `-1i64` for silence. For unsigned 8-bit audio the silent value is 128. For other formats it is zero. The rate, sample format and channel count stay the same.

| Stereo channel list | What you hear |
| --- | --- |
| `[1i64, 0i64]` | The left and right channels swap places. |
| `[0i64, 0i64]` | Both speakers play the left channel. |
| `[-1i64, 1i64]` | Only the right speaker plays. |

Use `sdl.convert_audio` or `sdl.audio_stream` to change the number of channels before mapping them.

## Mix samples and inspect bytes

- `sdl.mix(base, source, format, volume)?` returns a new byte buffer. Both inputs must have equal lengths. Gain ranges from `0.0` to `1.0`. Choose `u8`, `s8`, `s16le`, `s16be`, `s32le`, `s32be`, `f32le` or `f32be`. The inputs are raw interleaved samples with matching rates and channel counts. For a whole WAV file, use [Lantern sound](lantern.md) instead.
- `sdl.crc16(seed, data)` and `sdl.crc32(seed, data)` accept a previous checksum. Start with zero. `sdl.murmur3(data, seed)` hashes a single byte buffer. These are suitable for repeatable tests and asset checksums.
- `sdl.srgb_to_linear(channel)` and `sdl.srgb_from_linear(channel)` convert one `f32` color channel. `sdl.pq_to_nits(signal)` and `sdl.pq_from_nits(brightness)` convert the normalized PQ signal and brightness between 0 and 10,000 nits.

See [the standard module](../stdlib/modules/sdl/adapter.rv) and [the cross-platform tests](../tests/programs/media/sdl.rv) for working examples.

## See what you have

```sh
rustv1 --lantern
rustv1 --sdl
```

The first command identifies the engine commit. The second prints `RustV-SDL 3.4.14` and the downstream commit. A core-only installation prints `No native SDL`. Keep the compiler and libraries together. When filing a rendering bug, include both lines, the window size and the dimensions of the logical canvas.

## Follow a pointer through the renderer

Suppose the game draws 320 by 180 pixels in an 800 by 600 window with letterboxing and a window pixel density of one. The image is 800 by 450, with 75 pixels of padding above and below. A click at (400, 300) lands at (160, 90) in the game. A 25-pixel drag moves 10 game pixels. Only the absolute position uses the 75-pixel offset.

The [presentation code](../stdlib/sdl/src/presentation.rv) handles disabled, stretch, letterbox, overscan and integer scaling. It also accounts for pixel density, an explicit viewport and independent axis scales. A temporary render target has its own dimensions. Pointer input still refers to the main window.

| Section | RustV implementation | SDL integration |
| --- | --- | --- |
| Surface copies | [Integer](../stdlib/sdl/src/blit.rv) and [floating-point](../stdlib/sdl/src/blit_float.rv) | Both fallback paths for clipped and scaled copies, blend modes, tint, HDR and color conversion |
| Indexed copies | [Palette lookup](../stdlib/sdl/src/indexed.rv) | The 1-, 2-, 4- and 8-bit readers support palette changes, alpha and color keys. Cropping a packed row applies its starting bit offset separately on every line. |
| Packed copies | [Color conversion](../stdlib/sdl/src/packed.rv) and [channel exchange](../stdlib/sdl/src/swizzle.rv) | Bulk conversion between integer layouts, including 24-bit pixels. A key can leave selected destination pixels untouched. |
| Copy selection | [Dispatcher](../stdlib/sdl/src/dispatch.rv) and [scaled transfers](../stdlib/sdl/src/generated.rv) | Choose a copy path with the source and destination formats, tint, opacity and scaling mode. RustV handles all 168 entries from SDL’s generated table. |
| Cached sprites | [Run-length encoding](../stdlib/sdl/src/rle.rv) | Skip transparent pixels and locate a crop by its first row. This helps repeated draws near the bottom of tall sheets. Full-frame draws and crops at the top have more overhead. Lock the source before editing pixels. |
| Alpha copies | [Alpha blending](../stdlib/sdl/src/alpha.rv) | Per-pixel opacity, one opacity per surface, color keys and palette remapping. [Combine initialized words](native.md#mix-two-rows) to read both pixels before storing a result. |
| Lines and fills | [Software drawing](../stdlib/sdl/src/draw.rv) | Ten packed and blended point, line and fill entry points. Replaces five SDL software renderer files. |
| Rectangles | [Integer bounds](../stdlib/sdl/src/rect.rv) and [continuous bounds](../stdlib/sdl/src/frect.rv) | Overlap, intersection, union, clipped points, line clipping and display span |
| Renderer | [Logical presentation](../stdlib/sdl/src/presentation.rv) | Destination box, viewport and clip pixels, positions in both directions and event deltas |
| Time | [Dates and timestamps](../stdlib/sdl/src/calendar.rv) and [elapsed counters](../stdlib/sdl/src/timer.rv) | Gregorian dates, UTC conversion on Unix, Windows FILETIME, counter scaling and precise delay planning. |
| Events | [Event types and window IDs](../stdlib/sdl/src/events.rv), [queue selection](../stdlib/sdl/src/event_queue.rv) and [window state](../stdlib/sdl/src/window_events.rv) | Pick events to count, inspect or remove. Update focus, size and display flags. |
| Mouse | [Pointer state](../stdlib/sdl/src/mouse.rv) | Relative gain, subpixel movement, clipping, scroll steps and repeated clicks |
| Touch | [Contact changes](../stdlib/sdl/src/touch.rv) | Finger tracking across devices, normalized coordinates, pressure, lost input and mouse emulation |
| Pen | [Stylus state](../stdlib/sdl/src/pen.rv) | Proximity, seven axes, eraser tip, barrel buttons and generated touch and mouse input |
| Keyboard | [Layouts](../stdlib/sdl/src/keymap.rv) and [key transitions](../stdlib/sdl/src/keyboard.rv) | Default positions, Unicode names, modifier combinations, repeats, releases and numpad translation |
| Gamepad | [Binding decoder](../stdlib/sdl/src/gamepad.rv) | Names, label styles, axis ranges, thresholds, hat bits, event matching and polling |
| Blending | [Packed modes](../stdlib/sdl/src/blend.rv) | Custom color and alpha rules and their six components |
| Color matrices | [Primaries and YCbCr](../stdlib/sdl/src/matrices.rv) | Read-only RustV tables select the transform for the source and destination. SDL can share their addresses directly with graphics code. |
| Pixel formats | [Channel layouts](../stdlib/sdl/src/formats.rv) | Masks in both directions, cached format details, alpha lanes and the default color space |
| Surfaces | [Rectangle fills](../stdlib/sdl/src/fill.rv) and [row operations](../stdlib/sdl/src/surface.rv) | Clipped fills, overlapping moves, flips and alpha premultiplication |
| Triangles | [Coverage and texture sampling](../stdlib/sdl/src/triangle.rv) | Flat colors, vertex gradients, textured faces, shared edges, clipping, blend modes and color keys |
| Rotation | [Bounds and inverse mapping](../stdlib/sdl/src/rotate.rv) | Exact quarter turns, indexed and 32-bit surfaces, flipping and filtered sampling. Adapted from Andreas Schiffler’s SDL_gfx routines. |
| Scaling | [Crops and format selection](../stdlib/sdl/src/stretch.rv), [resizing](../stdlib/sdl/src/scale.rv) and [sample weights](../stdlib/sdl/src/sampling.rv) | Nearest-neighbor and bilinear, with dedicated loops for 2× and 4× zoom. Nearest-neighbor copies packed indices and pixels up to 16 bytes wide. Overlapping draws read a snapshot. |
| Software video textures | [Texture updates](../stdlib/sdl/src/texture.rv) | Read padded or separate planes, copy the affected groups, and select direct display or a cropped resize. The native SDL adapter allocates storage and snapshots overlapping input. |
| Video | [Frame conversion](../stdlib/sdl/src/frame.rv), [plane copies](../stdlib/sdl/src/video_convert.rv), [encoding](../stdlib/sdl/src/video_encode.rv) and [decoding](../stdlib/sdl/src/video_decode.rv) | Eight formats with 8-bit or 10-bit components. A partial stretch writes the luma pixels inside the rectangle and their shared chroma. The decoder adapts Adrien Descamps’s yuv2rgb under the BSD 3-Clause license. |
| Color | [Palettes](../stdlib/sdl/src/palette.rv) and [transfer functions](../stdlib/sdl/src/color.rv) | RGB and RGBA packing, nearest palette entry, 3-3-2 dithering, sRGB, HDR and primary transforms |
| Random | [Number streams](../stdlib/sdl/src/random.rv) | Bounded integer, raw word and fractional draws with the same seed progression as SDL |
| Memory streams | [Byte cursors](../stdlib/sdl/src/iostream.rv) and [file transfers](../stdlib/sdl/src/io_file.rv) | Seek, grow, read and write fixed or dynamic memory, encode integers and resume a partial transfer. SDL manages native file handles and callbacks. |
| Data | [Checksums](../stdlib/sdl/src/checksum.rv) | Incremental CRC-16 and CRC-32 and seeded Murmur3 |
| Audio | [Sample mixer](../stdlib/sdl/src/mixer.rv) | Signed and unsigned bytes, signed 16-bit and 32-bit samples, 32-bit floats and both byte orders |
| Audio conversion | [Formats](../stdlib/sdl/src/audio_convert.rv), [channels](../stdlib/sdl/src/channels.rv) and [resampling](../stdlib/sdl/src/resample.rv) | Integer and float conversion, channel layouts and sample rate changes for SDL streams |
| Audio queues | [Queue operations](../stdlib/sdl/src/audio_queue.rv) and [incremental conversion](../stdlib/sdl/src/audio_stream.rv) | Track available frames, preserve filter history and route channels across chunk boundaries. SDL owns the native chunks and device callbacks. |
| Clip conversion | [Audio specification](../stdlib/sdl/src/audio.rv) and [clip converter](../stdlib/sdl/src/clip.rv) | The portable SDK uses the same conversion routines without opening a device |

The mixer adds scaled samples with saturation. The integer paths round volume to 128 steps. The float paths keep the original gain unless its rounded step is zero. A partial final sample stays untouched. See the [native memory guide](native.md) for the byte views and buffers used at the C boundary.

## Follow focus into a game

When another window takes focus, RustV updates the window flags and filters duplicate notifications. SDL runs the watchers and stores the event. The Lantern input observer checks the window ID before reporting `event.focus_lost` and canceling active touches. [Tea Break](index.html#play/tea) uses this transition to pause. The browser player follows the same [focus rules](lantern.md#pause-when-the-player-leaves) with canvas and page events.

The fork also routes pinch gestures to the window named by the pinch event. The original 3.4.14 lookup misses that window ID. When reserving custom events, a request larger than the remaining range returns zero and leaves the available IDs intact.

## Follow a tap into a game

The first finger down takes control of the synthetic mouse when touch-to-mouse conversion is enabled. SDL converts normalized touch coordinates to window pixels. The upper edge of the range maps to the final pixel, so a touch at `x = 1.0` in a 320-pixel window reaches column 319. Moving a second finger leaves the primary pointer alone. Lifting the first finger releases the mouse button.

A hovering pen can move the pointer. Once a pen is touching, that pen owns the synthetic stream. A pressure change can generate touch motion without changing the coordinates. RustV handles those decisions and SDL delivers the events through its regular queue. [Lantern actions](lantern.md#bind-an-action) accept the resulting primary press as `"Tap"` on the native window. In a browser, the page receives pointer events directly.

## Follow a color into a surface

A [pixel-art sprite](index.html#play/flutter) defines a color for each symbol. A window or texture can store those colors in a different order and with fewer bits per channel. For example, RGB565 keeps the top five red bits, six green bits and five blue bits. Full red becomes `0xf800`. Reading that value gives back red 255 and an opaque alpha of 255. The 10-bit formats expand the whole 0 through 255 range into 0 through 1023.

Indexed surfaces keep a palette instead. RustV compares each entry's red, green, blue and alpha with the requested color. The closest entry wins and a tie goes to the lower index. An out-of-range index reads as transparent black. This mapping runs inside SDL when a surface needs it. In a Lantern game, pass colors such as `0xff0000` to `lantern.circle` and let the engine handle the format.

## Build from source

The Linux [Lantern SDK](lantern.md#build-the-development-sdk) uses the direct RustV-SDL build. Initialize both submodules once. The compiler can then build a native SDL program from a single RustV file.

```sh
git submodule update --init stdlib/lantern stdlib/rustv-sdl
make compiler-lantern
build/lantern-local/rustv1 --sdl
build/lantern-local/rustv1 build --sdl-host stdlib/rustv-sdl/bindings/examples/surface.rv -o build/surface
```

Use `use std sdl;` for the portable interface. A [native profile](native-projects.md) entry begins with `use rust native;` and can import `sdl3_sys::everything::*` for direct SDL3 calls. RustV supplies the matching static library. See the [binding examples](https://github.com/ktheindifferent/RustV-SDL/tree/main/bindings/examples) for surfaces, events and windows.

Use the [portable source guide](../stdlib/sdl/src/README.md) to find the routines behind the API. The SDK checks the Git revision, portable functions, source guides, native implementation and bindings against [the source lock](../stdlib/sdl.lock). CMake compiles the full device profile on Linux. Cargo uses the client declarations lowered from `bindings/native` and the static link information from `SDL3-cargo`. Packaging checks the exact set and contents of driver objects in the binding. Both the development SDK and the Linux archive include the matching sources, lock, notices and build scripts in `sources/rustv-sdl/`.

For a Cargo project using the same version of `sdl3-sys`, set `RUSTV_SDK` to the absolute path of `build/lantern-local` or the unpacked Linux Lantern SDK. Run this command from the project directory to use the packaged implementation and bindings.

```sh
RUSTV_SDL_DIRECT=1 RUSTV_SDL_BINDINGS=1 \
  sh "$RUSTV_SDK/sources/rustv-sdl/tools/cargo.sh" build --locked
```

`tools/cross.sh` is also available for the SDL overlay build. Set `SDL3_SOURCE_DIR` to an SDL 3.4.14 source directory for that path. The direct build needs only the packaged SDL sources.

For native games on Linux ARM64, follow [the source build](lantern.md#target-linux-arm64). The adapter selects the ARM64 channel mixer and six-lobe resampler. The scalar and NEON paths accumulate samples in different orders. Compare decoded audio with a tolerance when switching processors. [Audio contract tests](contract-tests.md#check-sdl-inputs-and-wave-streams) demonstrate how to check channel isolation, phase and output size.

## Package a local Android app

The Linux Lantern SDK includes the RustV-SDL implementation and the
[APK builder](https://github.com/ktheindifferent/RustV-SDL/blob/d2e78a96142d16f93a912b05be7b93ca90f02493/docs/direct.md#package-a-linked-android-game)
under `sources/rustv-sdl`. Use [Lantern Ink](lantern.md#target-android)
as a first app. Both the executable and the SDL library must target the
same Android ABI. Keep the `.note.android.ident` section in both files.
The packager reads their NDK targets and uses the higher
[minimum Android version](https://developer.android.com/ndk/guides/sdk-versions).
The SDL library targets API 21. The Lantern game targets API 22. The
packager checks the entry points, library alignment, signed manifest
and local debug signature before installing the output file. The build
uses the Android SDK, a JDK and SDL's Java activity loader. The native
code comes from the locked RustV-SDL sources.

The default APK has no Internet permission. A native shell test can
exercise file loading without an activity. Run code that uses the Java
VM in a test app. To host an HTTP fixture on the device, give the
standalone packager a separate application ID ending in `.test` and
`--test-loopback` after the version code. This installs a
[network policy](https://developer.android.com/privacy-and-security/security-config)
for that test app on Android 7 or later. It grants Internet permission,
permits plain HTTP only to `127.0.0.1` and preserves certificate checks.

## Scope

[SDL 3.4.14](https://github.com/libsdl-org/SDL/tree/147a8ee32dbf9ac02f3794964490687b6bbda1bc) is the reference release. The RustV-SDL repository maintains its original snapshot, the portable functions and the native profiles. RustV uses a Rust backend for native code generation. Platform libraries and drivers remain runtime dependencies. The macOS and Windows SDKs link the pinned upstream static library. The standalone SDL repository also supplies cross-build recipes for Android, MinGW and Emscripten.

The core SDK and browser use the portable RustV functions with [`emit-sync --slices`](native.md#call-from-a-safe-rust-host). The browser handles canvas and input through its own APIs. These targets work offline from a core checkout.
