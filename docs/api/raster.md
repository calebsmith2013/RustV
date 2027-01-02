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

Use `raster.encode(tile, "png")` to store 8-bit RGBA channels. For an opaque image, `raster.encode(tile, "png-rgb")` stores three 8-bit channels per pixel. This option returns an error if any alpha byte is below 255. Both produce a standard PNG file. The RGB writer can use a dynamic Huffman table for larger images with smooth gradients. The compressed bytes can vary between encoders. Decode either with `raster.decode` or `raster.decode_as(data, "png")`.

Compression and row filtering can change the encoded bytes without changing any pixels. Compare decoded pixels when checking a round trip.

QOI stores the RGBA channels losslessly. Decoding accepts RGB or RGBA input, checks each run against the image dimensions and requires a complete end marker.

Write an image to an in-memory byte buffer using a format name such as `png`, `jpeg`, `bmp` or `webp`. Use PNG, QOI or [32-bit BMP](../sdl.md#keep-a-transparent-bitmap) for lossless alpha. All three work in the browser. JPEG drops alpha. Unsupported formats and codec failures return errors.

The following formats also work on native, web and playground targets.

| Extension | Behavior |
|---|---|
| `ff` | Read big-endian 16-bit RGBA. Round samples to the nearest byte. Writing duplicates each byte into both halves of the sample. |
| `tga` | Use `decode_as` for TGA. Read palette, grayscale and true-color samples. Write 32-bit BGRA with run-length packets and a top-left origin. |
| `pbm`, `pgm`, `ppm`, `pam`, `pnm` | Read P1 through P7. PBM writes one-bit pixels at a luminance threshold of 128, PGM writes grayscale and PPM writes RGB. Choose PAM or PNM for RGBA. |
| `dds` | Read the first surface of DXT1, DXT3, DXT5 and equivalent DX10 textures, including one-bit transparency in BC1. The writer stores uncompressed RGBA. |
| `hdr` | Read linear RGBE, including old repeats and component runs. Highlights above one clip to white per channel. Writing drops alpha and a shared exponent can change a channel by one. |
| `ico` | Read the highest color depth, then the largest area. Write one PNG-backed icon at up to 256 pixels per side. |
| `gif` | Decode the first frame on the logical canvas. Write one frame. Fully transparent pixels share one palette entry and all other pixels are opaque. More than 256 colors require palette reduction. |
| `jpg`, `jpeg` | Read eight-bit sequential and progressive JPEG and 2–16 bit predictive lossless JPEG with Huffman coding. Predictive samples are converted to RGBA8 after reversing the point transform. Write a baseline JPEG at quality 75 with full color sampling. JPEG discards alpha. |
| `tif`, `tiff` | Read the first page with orientation. Classic TIFF and BigTIFF support unsigned samples, tiled and planar data, PackBits, LZW and Deflate. JPEG strips and tiles use the same RustV decoder as standalone files. Write one uncompressed RGBA strip with straight alpha. |
| `webp` | Read VP8 and VP8L, including the first frame of animations on a transparent canvas. Write lossless WebP (VP8L) preserving the RGB underneath transparent pixels. |
| `exr` | Read the first flat RGB or luminance image at full resolution. Use the display window, clipping samples to [0, 1]. Write uncompressed half-float RGBA scanlines. RLE, ZIP, ZIPS, PXR24, PIZ, B44, B44A, DWAA and DWAB decoding work on all targets. Deep images and subsampled channels are unsupported. |
| `avif` | Write a single lossless AV1 image with full-resolution RGB and an optional straight alpha plane. The reader does not support AVIF. |

### `raster.decode`

Detect a bitmap format from its header and decode a still RGBA image. Malformed input, an unknown header or excessive dimensions yields an error. Use `raster.decode_as` when detection is ambiguous.

### `raster.decode_as`

Decode with an explicit extension such as `tga` or `png` without a leading dot. Unknown formats and bytes incompatible with the selected decoder fail.

For an independent MJPEG packet, use `raster.decode_as(packet, "mjpeg")`. The packet must start and end with the JPEG markers. A baseline frame without any Huffman definition (DHT) before its first scan uses the standard T.81 Annex K tables. The decoder honors explicit tables and reports incomplete definitions. The `"jpeg"`, `"jpg"` and automatic decoders continue to require tables in the file. Extract individual packets from the container first.

## Crop and scale a region

Copy two pixels from the top row, enlarge the strip with crisp edges and fit a thumbnail in an eight-by-eight box. The doubled RGBA strip is four pixels wide. The thumbnail is eight by four because its source is twice as wide as it is tall.

```rustv playground
use std raster;

fn main() -> result<unit> {
    let tile = image_from_pixels(2, 2, [0xff0000ff, 0x00ff00ff, 0, 0])?;
    let strip = raster.crop(tile, 0, 0, 2, 1)?;
    let large = raster.resize(strip, 64, 32, "nearest")?;
    let doubled = raster.replicate_rgba(image_bytes(strip), 2, 1, 2, 0.3)?;
    let small = raster.thumbnail(large, 8, 8)?;
    print(int_text(image_width(image_rgba(4, 2, doubled)?)));
    print(int_text(image_width(small)));
    print(int_text(image_height(small)));
    return ok(());
}
```

```text
4
8
4
```

### `raster.crop`

Copy a rectangle starting at the zero-based upper-left pixel `x`, `y`. Width and height must be positive and the whole rectangle must fit within the source.

### `raster.resize`

Produce exact dimensions using `nearest`, `triangle`, `catmull-rom`, `gaussian` or `lanczos3` filtering. Filtering treats all four channels independently, including RGB values in transparent pixels. An unsupported filter or invalid target size returns an error.

To enlarge an opaque photo in approximate linear light, choose `"bilinear-srgb-fast"`. This mode requires both dimensions to grow by the same integer factor from 1 to 64. Any nonopaque pixel causes an error. The operation combines the [fast sRGB transfer, bilinear enlargement and inverse transfer](vision.md#enlarge-f32-image-bands) without storing the intermediate RGB images. It uses the same half-pixel centers and edge clamping as `vision.upsample_rgb_rows_f32`. Even at factor 1, the approximate transfer pair can change a channel by one or more levels. Use `"nearest"` for exact replication.

`nearest` maps each output pixel’s center to the source image. If the center falls exactly on an edge, it selects the pixel to the right or below. For example, resizing a row of 26 pixels to 11 copies source pixel 13 into output pixel 5, counting from zero.

### `raster.replicate_rgba`

Enlarge a complete straight RGBA8 buffer by repeating pixels. For example, `raster.replicate_rgba(hex"11223344", 1, 1, 2, 0.0)?` returns four copies of that pixel, including its alpha. The byte count must be exactly four times the input pixel count. Use a scale from 1 through 8. Both output dimensions must fit within 16,384 and the output must fit within 67,108,864 pixels and the target's image limit.

Set the last argument to a finite value from 0 through 1 for additional sharpening. The four adjacent RGB samples contribute to a high-pass filter after replication. Alpha and the outermost rows and columns are unchanged. At scale 1 with no sharpening, the original bytes are returned. For partial output or other kernels use [`resample.zoom_pixels`](resample.md#enlarge-an-rgba-region).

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

Draw `layer` over `base` with its top left at `(x, y)`. Signed coordinates can put part of the layer outside the image. The result has the dimensions of the base. Overlapping pixels use source-over alpha compositing on the stored color channels. A fully transparent layer leaves the underlying bytes unchanged, including the colors of transparent pixels.

## Rasterize a vector drawing

Decode a self-contained SVG with a specified intrinsic size. The example draws a small solid rectangle and prints its width. Keep artwork self-contained because the renderer disables referenced images.

```rustv playground
use std raster;

fn main() -> result<unit> {
    let data = b"<svg xmlns='http://www.w3.org/2000/svg' width='8' height='4'><rect width='8' height='4' fill='red'/></svg>";
    let image = raster.decode_svg(data)?;
    print(int_text(image_width(image)));
    return ok(());
}
```

```text
8
```

### `raster.decode_svg`

Render SVG or gzip-compressed SVGZ to RGBA at its intrinsic size. SVGZ decoding reads the first gzip member and checks its length and checksum. The expanded document must fit in 8 MiB. External and embedded image references are disabled. Malformed XML or oversized output yields an error.

Native, compiled web and playground programs use the same RustV renderer. `raster.decode_as` also accepts `"svg"` and `"svgz"`. Both names recognize compressed input by its header. The browser image size limits apply to vector drawings too.

Use paths, basic shapes, groups, transforms and local `<use>` instances. The renderer supports solid colors, gradients, patterns, stroke dashes and markers, clipping, masks and filter primitives. Inline styles and local stylesheets can select elements by tag, class, ID, descendant or child. This is a static drawing renderer with a limited CSS parser. Convert text to paths and embed presentation attributes when exporting artwork. Fonts, scripts, imported styles and raster image references are disabled.

When updating artwork from an earlier SDK, check antialiased edges, gradient interpolation and filtered regions. `rebeccapurple` resolves to `#663399`. Displacement maps apply the specified scale once to unassociated color values. Express an intended sampling offset of 4 pixels with `scale="8"` and a channel at full intensity.

Local references match the decoded ID exactly. For example, `href="#a"` selects `id="&#97;"` and leaves `id="a "` alone. For erosion and dilation, a positive integer radius `r` on one axis includes pixels from `x - r` through `x + r - 1` along that axis. The renderer clips the sample window to the image.

The reader accepts UTF-8 and the predefined and numeric XML references. It rejects document type subsets, more than 128 nested elements and more than 262,144 elements. Complex paths, repeated references, nested surfaces and filters also have work and memory limits. Simplify or flatten a drawing that exceeds a limit.

## Choose JPEG quality

Set the quality when sending a thumbnail or exporting an image. Like
`raster.encode` with the `jpeg` format, this discards alpha.

```rustv playground
use std raster;

fn main() -> result<unit> {
    let pic = image_from_pixels(2, 1, [0xff0000ff, 0x00ff0080])?;
    let file = raster.encode_jpeg(pic, 90)?;
    print(int_text(image_width(raster.decode(file)?)));
    ok(())
}
```

```text
2
```

### `raster.encode_jpeg`

Write a baseline JPEG with full color sampling. Quality must be an
integer from 1 through 100. Larger values use finer quantization.
Quality 75 gives the same bytes as `raster.encode(pic, "jpeg")`.
Even at 100 the color and transform steps can change pixel values.
