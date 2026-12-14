# QR codes and images

Use `std qr` for QR symbols and `std raster` for still-image conversion. Both modules use RustV's immutable `image`. Pass the same image to [LanternEngine](lantern.md), a file encoder, a scanner, or another task. These operations run on the native SDK. They do not require an open window.

## Make a scannable image

```rustv
use std encoding;
use std io;
use std qr;
use std raster;

fn main() -> result<unit> {
    let code = qr.encode(encoding.bytes("Welcome to RustV"), "medium")?;
    let picture = qr.image(code, 4, 8, false)?;
    let png = raster.encode(picture, "png")?;
    return io.write_bytes(png);
}
```

Save this as `hello.rv`, compile it with `rustv1 build hello.rv -o hello` and run `./hello > hello.png`. For a text terminal, replace the last three lines of the function with `return io.write_line(qr.unicode(code, 4, false)?);`. The default terminal palette assumes a dark background.

`qr.encode(data, level)?` accepts bytes and returns a `qr.Code`. Use `encoding.bytes` for UTF-8 or pass binary data directly. The correction levels in increasing order are `low`, `medium`, `quartile` and `high`. Their single-letter forms `L`, `M`, `Q` and `H` work in either case. A higher level leaves less room for data in a symbol of a given size. If the payload is too large, encoding returns an error.

| Call | Result |
| --- | --- |
| `qr.size(code)` | Number of modules in a row, before any border. |
| `qr.version(code)` | Symbol version from 1 through 40. |
| `qr.level(code)` | Full, lowercase correction level. |
| `qr.dark(code, column, row)` | `some(true)` for a filled square, `some(false)` for an unfilled one, or `none()` outside the symbol. |
| `qr.image(code, margin, scale, invert)?` | An RGBA texture. Each module occupies `scale` pixels per side. |
| `qr.svg(code, margin, invert)?` | An SVG string with a nominal scale of eight pixels per module. |
| `qr.unicode(code, margin, invert)?` | A multiline string using one terminal cell for two vertical modules. |

The margin is in modules on each side. A quiet border of four modules and a positive integer scale make a useful starting point. A raster's side length is `(qr.size(code) + 2 * margin) * scale`. Rendering checks the arithmetic and rejects zero scale or an oversized layout before allocating pixels. `invert` swaps the light and dark colors.

## Read one or more symbols

```rustv
use std io;
use std qr;
use std raster;

fn main() -> result<unit> {
    let raw = io.read_all(io.stdin(), 16_777_216)?;
    let picture = raster.decode(raw)?;
    for message in qr.read(picture)? {
        io.write_line(message)?;
    }
    return ok(());
}
```

Run the reader with `./reader < hello.png`. A blank picture gives an empty list. A detected symbol with unreadable data produces an error. `qr.read` expects UTF-8. Use `qr.read_bytes(picture)?` for arbitrary payloads, which returns `list<bytes>`. For a light-on-dark source, try `qr.read(raster.invert(picture)?)?`.

## Decode, transform and export

`raster.decode(data)?` guesses a bitmap format from its header. `raster.decode_as(data, "tga")?` supplies a known format. Pass an extension without a leading dot. `raster.encode(picture, "png")?` returns bytes suitable for [staged file writes](cli.md#stream-bytes). The browser supports PNG, [BMP](sdl.md#keep-a-transparent-bitmap) and QOI. On desktop, PNG, JPEG, BMP, GIF, TIFF, TGA, WebP and QOI are among the supported still-image formats. JPEG discards alpha and may change pixel values. The GIF decoder reads a single frame.

`raster.decode_svg(data)?` accepts SVG and gzip-compressed SVGZ. It draws the document to RGBA at its intrinsic size. Vector shapes work without system fonts. External and embedded image references are disabled. The decoder accepts up to 8 MiB of expanded SVG markup. For predictable rendering, use paths for labels or draw them as Lantern text after rasterization.

| Transformation | Behavior |
| --- | --- |
| `raster.crop(picture, x, y, w, h)?` | Copy a rectangle wholly inside the source, starting at the upper left. |
| `raster.resize(picture, w, h, filter)?` | Choose exact dimensions with `nearest`, `triangle`, `catmull-rom`, `gaussian` or `lanczos3`. Use `nearest` for hard pixel edges. |
| `raster.thumbnail(picture, w, h)?` | Fit within a bounding box, keeping proportions and avoiding enlargement. |
| `raster.rotate(picture, degrees)?` | Rotate clockwise in multiples of 90 degrees. |
| `raster.flip(picture, horizontal)?` | Reflect left to right when true, top to bottom when false. |
| `raster.invert(picture)?` | Invert RGB and keep alpha unchanged. |

The original pixels remain available after a transformation. Each image side must lie between 1 and 16,384 with a maximum area of 67,108,864 pixels. Individual codecs also have limits. Bound file reads using `io.read_all` to avoid accepting an unlimited compressed input.

## Check a symbol after drawing

A [Lantern frame](lantern.md) can include a QR symbol beside a title or
illustration. Keep the four-module margin clear. Pass the finished image to
`qr.read` and compare the decoded text with the original message before
exporting it. For the example above, the result should be a one-element
list containing `"Welcome to RustV"`.

Try a second check with `raster.rotate(picture, 90)?`. A quarter turn
preserves square modules, so the rotated code should carry the same text.

The [native checks](../tests/qr.rv) include multi-byte text, binary payloads, rejected input, exact SVG and raster comparisons, rotations, straight alpha and checked command-line ranges.
