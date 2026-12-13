# Create and scan QR codes

Encode a byte payload once and choose an image, SVG or text rendering. The symbol is a grid of square modules. A border of four modules on each side gives a useful quiet zone. See [QR codes and images](../qr.md) for saving a PNG.

## Inspect a symbol before drawing

Request medium error correction and inspect the selected version and width. Coordinates start at the top left of the symbol before adding the margin. The upper-left corner of the finder pattern is dark.

```rustv playground
use std qr;

fn main() -> result<unit> {
    let code = qr.encode(b"Hello", "M")?;
    print(qr.level(code));
    print(int_text(qr.version(code)));
    print(int_text(qr.size(code)));
    if qr.dark(code, 0, 0) == some(true) { print("Dark corner"); }
    return ok(());
}
```

```text
medium
1
21
Dark corner
```

Try the payload `b"Hello, RustV!"` at level `"M"`, then `"H"`. The higher correction level needs a larger symbol for this message. The version rises from 1 to 2 and the width from 21 to 25.

### `qr.encode`

Encode bytes at correction level `low`, `medium`, `quartile` or `high`. The short forms `L`, `M`, `Q` and `H` work in either case. Unknown levels and payloads that cannot fit return errors.

### `qr.level`

Return the correction level as a full lowercase name even if the encoder received a one-letter abbreviation.

### `qr.version`

Return the selected QR version from 1 through 40. Larger versions have more modules on each side.

### `qr.size`

Count the modules on one side, excluding any border or pixel scaling.

### `qr.dark`

Test a module at zero-based column `x` and row `y`. The option contains true for dark and false for light. Out-of-range positions give `none()`.

## Render and read text or binary data

Convert a message to an image with four pixels per module. Read it back as text, then repeat with a non-UTF-8 payload. The byte reader preserves `00ff`. To save a file, pass the image to `raster.encode`.

```rustv playground
use std encoding;
use std qr;

fn main() -> result<unit> {
    let code = qr.encode(b"RustV", "medium")?;
    let image = qr.image(code, 4, 4, false)?;
    for message in qr.read(image)? { print(message); }
    let binary = qr.image(qr.encode(hex"00ff", "high")?, 4, 4, false)?;
    for data in qr.read_bytes(binary)? { print(encoding.hex(data)); }
    return ok(());
}
```

```text
RustV
00ff
```

### `qr.image`

Render a square RGBA image with `margin` modules on each side and `scale` pixels per module. The side length is `(qr.size(code) + 2 * margin) * scale`. Inversion swaps black and white. Zero scale and oversized layouts fail.

### `qr.read`

Scan an image for QR symbols and decode each payload as UTF-8. No detected symbols give an empty list. An unreadable symbol or invalid text returns an error.

### `qr.read_bytes`

Scan an image and return each decoded payload as raw bytes. An empty list means no symbols were detected. A detected grid that fails decoding gives an error.

## Choose vector or terminal output

Print the length of the generated SVG and display a compact Unicode symbol below it. The text version assumes a dark terminal background. Set its final argument to true for the opposite polarity.

```rustv playground
use std qr;
use std text;

fn main() -> result<unit> {
    let code = qr.encode(b"RustV", "L")?;
    let svg = qr.svg(code, 4, false)?;
    print(int_text(text.byte_len(svg)));
    print(qr.unicode(code, 4, false)?);
    return ok(());
}
```

```text
4332
█████████████████████████████
█████████████████████████████
████ ▄▄▄▄▄ █▀ █ ▄█ ▄▄▄▄▄ ████
████ █   █ █▄ █▀▄█ █   █ ████
████ █▄▄▄█ █ ██▀ █ █▄▄▄█ ████
████▄▄▄▄▄▄▄█ ▀ ▀ █▄▄▄▄▄▄▄████
████▄▄▀ █▀▄▄▀▄ ███ ▄▄█▄▄▀████
█████▄ ▄ █▄▄▄█▄▀▄▄███ ▄▀▄████
████▄█▄▄█▄▄█▀ ▄▀▄█▄▀  █▀▄████
████ ▄▄▄▄▄ █▄  ▀▀ █ ▀██▄█████
████ █   █ █▀▀▀ ██▄ ▄ █▀ ████
████ █▄▄▄█ █▀▄▄█▄▀▀▀▄█▄█▄████
████▄▄▄▄▄▄▄█▄▄█▄▄██▄▄█▄▄█████
█████████████████████████████
▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀
```

### `qr.svg`

Return scalable SVG markup with a nominal eight pixels per module. Set `invert` to draw white on black. An oversized layout returns an error.

### `qr.unicode`

Return a multiline text rendering that combines two vertical modules per terminal cell. Margin is measured in modules. Invert to swap the light and dark areas.
