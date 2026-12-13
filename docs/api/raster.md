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
