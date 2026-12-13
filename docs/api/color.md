# Build, compare and display palettes

Keep a `color.Value` while adjusting a color, then convert to a packed integer or text when you draw or print it. See [Color and palettes](../color.md) for a rendered comparison of interpolation spaces.

## Parse a swatch and describe it

A name and a hexadecimal spelling can describe the same color. The example prints the hexadecimal and HSL forms of teal, then a compact RGB form of the same channels.

```rustv playground
use std color;

fn main() -> result<unit> {
    let teal = color.parse("teal")?;
    print(color.hex(teal));
    print(color.format(teal, "hsl", false)?);
    print(color.format(color.rgb(0, 128, 128), "rgb", true)?);
    return ok(());
}
```

```text
#008080
hsl(180, 100.0%, 25.1%)
rgb(0,128,128)
```

### `color.parse`

Read a named, hexadecimal or functional color spelling. Accepted forms include `teal`, `#abc`, `#11223380`, `rgb(10, 20, 30)` and `hsl(120, 60%, 45%)`. Unrecognized text returns an error.

### `color.hex`

Format a value as lowercase hexadecimal with a leading hash. A nonopaque value includes a final alpha byte.

### `color.rgb`

Create an opaque color from unsigned red, green and blue channels. Each channel is capped at 255.

### `color.format`

Format a color using `hex`, `rgb`, `rgb-float`, `hsl`, `hsv`, `lab`, `lch`, `oklab`, `oklch` or `cmyk`. Compact form removes spaces and the hash on hex colors. Unknown formats fail.

## Pack pixels for drawing

Use a 24-bit RGB number for an opaque drawing color and 32-bit RGBA for a pixel with alpha. The example converts both back to hex to show the difference.

```rustv playground
use std color;

fn main() {
    let solid = color.from_rgb(0x356abb);
    let glass = color.from_rgba(0x356abb80);
    print(color.hex(color.from_rgb(color.packed(solid))));
    print(color.hex(color.from_rgba(color.packed_rgba(glass))));
}
```

```text
#356abb
#356abb80
```

### `color.from_rgb`

Read the low 24 bits of an integer in `0xRRGGBB` order and set the color to opaque.

### `color.from_rgba`

Read the low 32 bits in `0xRRGGBBAA` order. The least significant byte is alpha.

### `color.packed`

Convert the RGB channels to an integer in `0xRRGGBB` order, discarding alpha. Use this form with `lantern.rect`.

### `color.packed_rgba`

Pack all four channels as `0xRRGGBBAA` for image pixels. Zero alpha means fully transparent.

## Edit one coordinate

Extract HSL components, raise lightness and preserve the other coordinates. HSL and HSV express hue in degrees and the remaining coordinates as fractions. RGB uses byte values represented as doubles. RGB-float uses fractions.

```rustv playground
use std color;

fn main() -> result<unit> {
    let blue = color.parse("steelblue")?;
    let c = color.components(blue, "hsl")?;
    let light = color.make("hsl", c.first, c.second, c.third + 0.1f64, c.alpha)?;
    print(color.hex(light));
    return ok(());
}
```

```text
#699bc4
```

### `color.components`

Convert to `first`, `second`, `third` and `alpha` coordinates of type `f64`. Choose RGB, RGB-float, HSL, HSV, Lab, LCh, OkLab, OkLCh, XYZ or LMS. Unknown spaces yield an error.

### `color.make`

Create a display color from three coordinates and fractional alpha in a supported component space. Supply finite values. Conversion to sRGB can clip out-of-gamut colors.

## Check a label on translucent paint

Composite the paint onto its actual background before measuring contrast. This example chooses a black or white label, prints the contrast ratio, then compares two different brightness measures.

```rustv playground
use std color;
use std text;

fn main() -> result<unit> {
    let paper = color.parse("white")?;
    let wash = color.parse("#24549c80")?;
    let background = color.composite(paper, wash);
    let ink = color.text_color(background);
    print(color.hex(ink));
    print(text.fixed(color.contrast(ink, background), 2)?);
    print(text.decimal(color.luminance(background)));
    print(text.decimal(color.brightness(background)));
    return ok(());
}
```

```text
#000000
8.76
0.38803454344271243
0.6506980392156863
```

### `color.composite`

Place the second color over the first, accounting for alpha. Use an opaque backdrop for the final displayed color of a translucent layer.

### `color.text_color`

Choose a black or white foreground for a background color. Use `color.contrast` to measure the chosen pair.

### `color.contrast`

Compute a relative-luminance contrast ratio for two colors. Equal colors give 1. Black and white give 21.

### `color.luminance`

Compute relative luminance from the RGB channels. Composite transparent colors first to account for the surface underneath.

### `color.brightness`

Estimate brightness using weighted RGB channels. Use relative luminance when computing contrast ratios.

## Vary lightness and saturation

Make two lighter and darker variants, then change saturation by a fraction. The final two swatches compare a grayscale conversion with a chosen neutral gray.

```rustv playground
use std color;

fn main() -> result<unit> {
    let base = color.parse("coral")?;
    print(color.hex(color.lighten(base, 0.1f64)));
    print(color.hex(color.darken(base, 0.1f64)));
    print(color.hex(color.saturate(base, 0.2f64)));
    print(color.hex(color.desaturate(base, 0.2f64)));
    print(color.hex(color.grayscale(base)));
    print(color.hex(color.gray(0.5f64)));
    return ok(());
}
```

```text
#ffa483
#ff5a1d
#ff7f50
#ee8762
#a4a4a4
#808080
```

### `color.lighten`

Increase HSL lightness by the supplied fractional amount. A change of `0.1f64` adds ten percentage points.

### `color.darken`

Decrease HSL lightness by a fractional amount. Positive amounts move a swatch toward black.

### `color.saturate`

Increase HSL saturation by a fractional amount. An already fully saturated color cannot become more saturated.

### `color.desaturate`

Reduce HSL saturation by a fractional amount. A saturation of zero gives a neutral tone.

### `color.grayscale`

Convert a color to a gray tone derived from the original channels.

### `color.gray`

Construct a neutral gray at a chosen lightness between zero and one, from black to white.

## Explore related hues

Rotate a hue by a third of a turn and then a half turn. Compare the original with a simulated view. Use shape and text alongside color in interfaces that convey status.

```rustv playground
use std color;

fn main() -> result<unit> {
    let base = color.parse("tomato")?;
    print(color.hex(color.rotate(base, 120.0f64)));
    print(color.hex(color.complement(base)));
    print(color.hex(color.simulate(base, "deuteranopia")?));
    return ok(());
}
```

```text
#47ff63
#47e3ff
#b9a639
```

### `color.rotate`

Rotate hue by a number of degrees around the color wheel. Use a negative value for the opposite direction.

### `color.complement`

Return the hue opposite the supplied color, equivalent to a 180-degree rotation.

### `color.simulate`

Preview a color for `protanopia`, `deuteranopia` or `tritanopia`. The short forms `prot`, `deuter` and `trit` are also accepted. Unknown simulations fail.

## Sample a color ramp

Mix two colors directly for a single midpoint. To sample several positions across multiple stops, build the gradient once. The middle sample of a three-stop gradient equals its second stop.

```rustv playground
use std color;

fn main() -> result<unit> {
    let start = color.parse("navy")?;
    let end = color.parse("coral")?;
    print(color.hex(color.mix(start, end, 0.5f64, "oklab")?));
    let ramp = color.gradient([start, color.parse("mintcream")?, end], "oklab")?;
    for t in [0.0f64, 0.25f64, 0.5f64, 0.75f64, 1.0f64] {
        print(color.hex(color.sample(ramp, t)?));
    }
    return ok(());
}
```

```text
#77577a
#000080
#688ac2
#f5fffa
#ffc2a7
#ff7f50
```

### `color.mix`

Interpolate two colors in RGB, HSL, Lab, LCh, OkLab or OkLCh. The fraction is clamped to zero through one. Unknown spaces and non-finite fractions are errors.

### `color.gradient`

Build a reusable gradient with evenly spaced stops in a supported interpolation space. Fewer than two stops or an unsupported space returns an error.

### `color.sample`

Evaluate a gradient at a finite position, clamping to the first or last stop outside zero through one. A non-finite position fails.

## Find a familiar color name

Find three close names and print their perceptual distances. A lower value represents a closer match. The full list includes names that share identical colors.

```rustv playground
use std color;
use std text;

fn main() -> result<unit> {
    let target = color.parse("#367db8")?;
    print(int_text(list_len(color.named())));
    for swatch in color.nearest(target, 3) {
        let delta = color.distance(target, swatch.value, "CIEDE2000")?;
        print(text_join([swatch.name, text.fixed(delta, 2)?], " "));
    }
    return ok(());
}
```

```text
148
steelblue 2.31
dodgerblue 9.32
royalblue 10.18
```

### `color.named`

Return the built-in list of 148 named colors. Each record has `name` text and a color `value`.

### `color.nearest`

Return up to `limit` nearby named colors ordered by CIEDE2000 distance. A zero limit yields an empty list.

### `color.distance`

Compute the perceptual difference using `CIE76` or `CIEDE2000`. Metric names ignore ASCII case. An unknown metric produces an error.

## Generate a distinct palette

Use a random starting swatch as a fixed color and let the native optimizer choose the remaining three. The result varies between runs. Disable history when you only need the final palette.

```rustv
use std color;
use std text;

fn main() -> result<unit> {
    let first = color.random("vivid")?;
    let palette = color.distinct(4, "CIEDE2000", [first], false)?;
    for value in palette.colors { print(color.hex(value)); }
    print(text.decimal(palette.minimum));
    return ok(());
}
```

### `color.random`

Sample a color with the native `vivid`, `rgb`, `gray` or `lch_hue` strategy. An unknown strategy returns an error.

### `color.distinct`

Optimize a palette of 2 through 256 colors using `CIE76` or `CIEDE2000`. Fixed colors count toward the total. The result exposes `colors`, `minimum` separation and optional iteration snapshots in `history`. Too many fixed colors or an unsupported metric gives an error.

## Format terminal labels

Choose a palette index or a full foreground sequence. For a complete label use `color.paint`. The example keeps styling off so redirected output stays plain. Try `24bit` in a compatible terminal.

```rustv playground
use std color;
use std text;

fn main() -> result<unit> {
    let ink = color.parse("teal")?;
    print(int_text(color.ansi_index(ink)));
    print(int_text(text.byte_len(color.ansi(ink, true))));
    print(color.paint("Ready", some(ink), none(), "off", true, false, false)?);
    return ok(());
}
```

```text
30
17
Ready
```

### `color.ansi_index`

Map a color to an index in the terminal’s 256-color palette.

### `color.ansi`

Return a foreground escape sequence. True selects 24-bit color and false selects the 8-bit palette. The caller supplies the text and reset sequence.

### `color.paint`

Return styled text with optional foreground and background plus bold, italic and underline flags. Use `24bit`, `8bit` or `off`. An unsupported mode yields an error.
