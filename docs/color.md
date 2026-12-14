# Color and palettes

Import `use std color;` to read and transform colors, compare swatches or supply pixels to [LanternEngine](lantern.md). Use a `color.Value` while editing. Convert to packed integers at the drawing boundary.

![A LanternEngine rendering of nine samples across each of six color spaces](assets/color-study.png)

All six rows start with the same blue, pass through mint and end at coral. Look at the seventh column. HSL takes a vivid green route between mint and coral, while RGB passes through a muted olive. Choose a space using the effect you want. [Edit the stops in the browser](index.html#play/swatches).

## Choose a readable label

```rustv
use std color;
use std text;

fn main() -> result<unit> {
    let background = color.parse("white")?;
    let ink = color.text_color(background);
    print(color.hex(ink));
    print(text.fixed(color.contrast(background, ink), 2)?);
    return ok(());
}
```

This prints `#000000` and `21.00`. [Try a different background](index.html#play/contrast). Use `color.luminance(value)` for relative luminance, `color.brightness(value)` for a weighted RGB estimate and `color.contrast(a, b)` for the luminance contrast ratio. These operations use the color channels. For translucent paint, first use `color.composite(backdrop, paint)` with an opaque backdrop.

## Convert formats

`color.parse(text)` accepts named colors such as `teal`, compact or full hexadecimal colors with optional alpha, and functional forms such as `rgb(255, 128, 0)` and `hsl(120, 60%, 45%)`. Invalid input returns an error. `color.hex(value)` emits lowercase hex with a leading `#`, adding an alpha byte for a nonopaque value.

| Call | Representation |
| --- | --- |
| `rgb(red, green, blue)` | Unsigned channels clamped to 255. |
| `gray(lightness)` | An `f64` lightness between zero and one. |
| `from_rgb(n)` and `packed(value)` | Low 24 bits in `0xRRGGBB` order, as used by `lantern.rect` and `lantern.text`. |
| `from_rgba(n)` and `packed_rgba(value)` | Low 32 bits in `0xRRGGBBAA` order, as returned by `lantern.pixel`. |
| `format(value, space, compact)?` | Formatted text for `hex`, `rgb`, `rgb-float`, `hsl`, `hsv`, `lab`, `lch`, `oklab`, `oklch` or `cmyk`. Compact output removes spaces and drops the hash for hex. |
| `components(value, space)?` | A `color.Components` record with `first`, `second`, `third` and `alpha` fields of type `f64`. |
| `make(space, x, y, z, alpha)?` | Build a display color from finite coordinates. Out-of-gamut colors may be clipped on conversion to sRGB. |

Use `components` and `make` together to edit a single coordinate. RGB coordinates are bytes supplied as doubles. RGB-float channels and alpha run from zero to one. In HSL and HSV the hue is in degrees, followed by two fractions. Use the coordinate order in the names `Lab`, `LCh`, `OkLab`, `OkLCh`, `XYZ` or `LMS` for the remaining spaces. Names are case-insensitive.

```rustv
let base = color.parse("steelblue")?;
let c = color.components(base, "hsl")?;
let brighter = color.make("hsl", c.first, c.second, c.third + 0.1f64, c.alpha)?;
print(color.hex(brighter));
```

`color.lighten`, `darken`, `saturate` and `desaturate` change HSL components by an amount. `rotate(value, degrees)` changes hue. `complement(value)` rotates it by 180 degrees. `grayscale(value)` produces a gray tone. `simulate(value, kind)?` previews `protanopia`, `deuteranopia` or `tritanopia`.

## Sample a gradient

Use `color.mix(left, right, fraction, space)?` to interpolate between two colors. For two or more evenly spaced stops, build a reusable `color.Gradient`. Both calls support RGB, HSL, Lab, LCh, OkLab and OkLCh. A finite position clamps to the interval from zero to one. Nonfinite positions return an error.

```rustv
let first = color.parse("#fc0")?;
let last = color.parse("navy")?;
let ramp = color.gradient([first, last], "oklab")?;
for position in [0.0f64, 0.5f64, 1.0f64] {
    print(color.hex(color.sample(ramp, position)?));
}
```

To render the image above, build the [native example](../examples/lantern/color_study.rv) with an engine-enabled SDK. Redirect stdout to a PNG. Pass any two or more color stops to replace the defaults.

```sh
"$RUSTV_SDK/rustv1" build examples/lantern/color_study.rv -o color-study
./color-study > study.png
./color-study navy '#ffca47' tomato > warm.png
```

## Compare palettes

`color.named()` returns 148 `color.Named` records, each with a `name` and `value`. `color.nearest(value, count)` returns up to that many close named matches. `color.distance(a, b, metric)?` returns a perceptual distance for `CIE76` or `CIEDE2000`. Smaller numbers indicate a closer match.

Two operations require a native build.

- `color.random(strategy)?` samples a color using `vivid`, `rgb`, `gray` or `lch_hue`.
- `color.distinct(count, metric, fixed, history)?` optimizes a palette on a worker. Supply 2 through 256 total colors and at most that many fixed colors. An empty `list<color.Value>()` leaves every color free. The result contains `colors` in display order, `minimum` and `history`. When some colors are free, the optimizer scores separations involving a free color. When all are fixed, the SDK measures the closest pair directly. With history enabled, each sampled iteration records `index`, `temperature`, `mean`, `minimum`, the closest indices `first` and `second` and the current `colors`.

## Style a terminal

`color.paint(text, foreground, background, mode, bold, italic, underline)?` returns text. Use `some(value)` for a color and `none()` for the terminal default. Choose `"24bit"`, `"8bit"` or `"off"`. Use `color.ansi_index(value)` to get a palette index and `color.ansi(value, truecolor)` to get just a foreground escape sequence. For automatic selection, consult [terminal capabilities](cli.md).

```rustv
let background = color.parse("teal")?;
let foreground = color.text_color(background);
let mode = if io.stdout_terminal() { "24bit" } else { "off" };
print(color.paint(" ready ", some(foreground), some(background), mode, true, false, false)?);
```

The snippet uses `use std io;` in addition to `use std color;`. See the [color API](api/color.md) for additional ways to format and blend colors.
