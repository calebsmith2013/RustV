# Decode, edit and encode images

A RustV `image` holds RGBA pixels. Transformations return new images and leave their inputs available. Check dimensions before allocating large images. Native images allow up to 16,384 pixels per side and 67,108,864 pixels total. The playground has a smaller budget. See [QR codes and images](../qr.md) for file examples.

## Round-trip a tiny PNG

Make a two-pixel image and encode it in memory. Decode the PNG once by detection and once by giving its extension. Both images have a width of two.

```rustv playground
use std raster;

fn main() -> result<unit> {
    let tile = image_from_pixels(2, 1, [0xff0000ff, 0x00ff0080])?;
    let data = raster.encode(tile, "png")?;
    let detected = raster.decode(data)?;
    let specified = raster.decode_as(data, "png")?;
    print(int_text(image_width(detected)));
    print(int_text(image_width(specified)));
    return ok(());
}
```

```text
2
2
```

### `raster.encode`

Write an image to an in-memory byte buffer using a format name such as `png`, `jpeg`, `bmp` or `webp`. Use PNG, QOI or [32-bit BMP](../sdl.md#keep-a-transparent-bitmap) for lossless alpha. All three work in the browser. JPEG drops alpha. Unsupported formats and codec failures return errors.

### `raster.decode`

Detect a bitmap format from its header and decode a still RGBA image. Malformed input, an unknown header or excessive dimensions yields an error. Use `raster.decode_as` when detection is ambiguous.

### `raster.decode_as`

Decode with an explicit extension such as `tga` or `png` without a leading dot. Unknown formats and bytes incompatible with the selected decoder fail.

## Crop and scale a region

Copy two pixels from the top row, enlarge the strip with crisp edges and fit a thumbnail in an eight-by-eight box. The thumbnail is eight by four because its source is twice as wide as it is tall.

```rustv playground
use std raster;

fn main() -> result<unit> {
    let tile = image_from_pixels(2, 2, [0xff0000ff, 0x00ff00ff, 0, 0])?;
    let strip = raster.crop(tile, 0, 0, 2, 1)?;
    let large = raster.resize(strip, 64, 32, "nearest")?;
    let small = raster.thumbnail(large, 8, 8)?;
    print(int_text(image_width(small)));
    print(int_text(image_height(small)));
    return ok(());
}
```

```text
8
4
```

### `raster.crop`

Copy a rectangle starting at the zero-based upper-left pixel `x`, `y`. Width and height must be positive and the whole rectangle must fit within the source.

### `raster.resize`

Produce exact dimensions using `nearest`, `triangle`, `catmull-rom`, `gaussian` or `lanczos3` filtering. An unsupported filter or invalid target size returns an error.

### `raster.thumbnail`

Fit within the supplied bounding box while preserving proportions and avoiding enlargement. Invalid dimensions fail.

## Rotate, reflect and invert

Turn a horizontal strip into a vertical one, reverse its rows and invert the RGB channels. The alpha bytes stay unchanged. Inspect the output dimensions before reading its pixels.

```rustv playground
use std encoding;
use std raster;

fn main() -> result<unit> {
    let tile = image_from_pixels(2, 1, [0xff0000ff, 0x00ff0080])?;
    let turned = raster.rotate(tile, 90)?;
    let mirrored = raster.flip(turned, false)?;
    let result_image = raster.invert(mirrored)?;
    print(int_text(image_height(result_image)));
    print(encoding.hex(image_bytes(result_image)));
    return ok(());
}
```

```text
2
ff00ff8000ffffff
```

### `raster.rotate`

Rotate clockwise through a whole number of quarter turns. Degrees must be a multiple of 90. Odd quarter turns exchange width and height.

### `raster.flip`

Reflect an image left to right when `horizontal` is true, or top to bottom when false. The dimensions stay the same.

### `raster.invert`

Replace each red, green and blue byte with its complement while keeping alpha unchanged.

## Make a two-color sprite

Turn a row of red, green and blue pixels into a mask. The green pixel is lighter than the other two, so it survives the cutoff. Multiply that mask by a warm gold color. The alpha channel follows each pixel through the three steps.

```rustv playground
use std raster;
use std encoding;

fn main() -> result<unit> {
    let row = image_from_pixels(3, 1, [0xff0000ff, 0x00ff0080, 0x0000ffff])?;
    let gray = raster.grayscale(row)?;
    let mask = raster.threshold(gray, 100)?;
    let gold = raster.tint(mask, 0xffcc55ff)?;
    print(encoding.hex(image_bytes(gold)));
    return ok(());
}
```

```text
000000ffffcc5580000000ff
```

### `raster.grayscale`

Replace the three color channels with the rounded sum of 21.26% red, 71.52% green and 7.22% blue. Keep the original alpha.

### `raster.threshold`

Turn a pixel white if its grayscale value reaches `cutoff`, black otherwise. Keep alpha unchanged. Supply an integer from 0 to 255.

### `raster.tint`

Multiply each channel by the corresponding byte of a `0xRRGGBBAA` color, dividing by 255 and rounding. A white tint with full alpha leaves the image unchanged. Use `0xffffff80` for about half opacity.

## Soften and layer a sprite

A red pixel sits next to a transparent one. Averaging them creates translucent red. The hidden blue under the transparent pixel never bleeds into the blur. Place the result over an opaque black background using signed coordinates.

```rustv playground
use std raster;
use std encoding;

fn main() -> result<unit> {
    let ink = image_from_pixels(2, 1, [0xff0000ff, 0x0000ff00])?;
    let blocks = raster.pixelate(ink, 2)?;
    let soft = raster.blur(ink, 1)?;
    print(encoding.hex(image_bytes(blocks)));
    let paper = image_from_pixels(3, 1, [0x000000ff; 3])?;
    let picture = raster.overlay(paper, soft, 1i64, 0i64)?;
    print(encoding.hex(image_bytes(picture)));
    return ok(());
}
```

```text
ff000080ff000080
000000ff800000ff800000ff
```

### `raster.pixelate`

Divide the image into square blocks starting at the top left. Each block receives its average alpha and its color weighted by alpha. Edge blocks use only the pixels inside the image. Choose a positive block size in pixels. Size 1 leaves the image unchanged.

### `raster.blur`

Apply a square box blur in one pass. A radius of 1 averages up to nine neighboring pixels including the center. The calculation weights colors by alpha and clips the square at each edge. A radius of 0 leaves the image unchanged.

### `raster.overlay`

Draw `layer` over `base` with its top left at `(x, y)`. Signed coordinates can put part of the layer outside the image. The result has the dimensions of the base. Overlapping pixels use source-over alpha compositing on the stored color channels.

## Rasterize a vector drawing

Decode a self-contained SVG with a specified intrinsic size. The example draws a small solid rectangle and prints its width. Keep artwork self-contained because the renderer disables referenced images.

```rustv
use std raster;

fn main() -> result<unit> {
    let data = b"<svg xmlns='http://www.w3.org/2000/svg' width='8' height='4'><rect width='8' height='4' fill='red'/></svg>";
    let image = raster.decode_svg(data)?;
    print(int_text(image_width(image)));
    return ok(());
}
```

### `raster.decode_svg`

Render SVG or gzip-compressed SVGZ to RGBA at its intrinsic size. The expanded document must fit in 8 MiB. External and embedded image references are disabled. Invalid markup or oversized output yields an error.
