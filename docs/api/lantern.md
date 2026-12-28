# Draw frames and build interactive programs

Use `use lantern;` for the portable math, texture and model helpers. The Lantern SDK adds frames, sprites, sound and a window loop. Many examples also run in the browser. Start with [visual development](../lantern.md), [music](../lantern-music.md) or the [synchronous host API](engine.md).

## Start a sketch

Move a ball along a lazy figure eight. Change one of the speeds or hold the pointer down to draw a trail. Press Escape to finish.

```rustv playground
use lantern;
use std math;

fn draw(lantern.Frame page, lantern.Input event) -> result<unit> {
    if !event.left || event.frame == 0 { lantern.clear(page, 0x172343); }
    let x = 96.0 + 72.0 * math.sin(event.elapsed * 2.0);
    let y = 54.0 + 31.0 * math.sin(event.elapsed * 4.0);
    return lantern.circle(page, x, y, 8.0, 0xffbc61);
}

fn main() -> result<unit> {
    return lantern.sketch("Firefly", 192, 108, draw);
}
```

### `lantern.sketch`

Open a window and call a drawing function or [inline callback](../lantern-sketch.md#paint-with-a-callback) at up to 60 updates per second. The function takes a frame and an input snapshot and returns `result<unit>`. The same frame persists across calls. Escape and closing the window end the sketch. Drawing errors reach the caller. Desktop scale is the largest integer from 1 to 8 that fits 960 × 540 pixels, or 1 for larger canvases. For sound, custom settings or explicit game state, use `lantern.run`.

The `mut fn` callback can also change a local variable declared with `let mut` before the call. See [Keep a score between frames](../lantern-sketch.md#keep-a-score-between-frames) for a runnable counter.

## Draw a badge and a trail

Drag the badge around its six-sided backing. Form the ribbon from a concave outline. Reuse the very same points to draw a thin edge around it.

```rustv playground
use lantern;

fn draw(lantern.Frame page, lantern.Input event) -> result<unit> {
    lantern.backdrop(page, 0x201746, 0x945485)?;
    let home = lantern.center(page);
    let point = if event.left { lantern.pointer(event) } else { home };
    let ribbon = [
        lantern.Vec2(77.0, 66.0), lantern.Vec2(115.0, 66.0),
        lantern.Vec2(118.0, 98.0), lantern.Vec2(96.0, 88.0),
        lantern.Vec2(74.0, 98.0),
    ];
    lantern.fill_polygon(page, ribbon, 0xe76157)?;
    lantern.stroke(page, ribbon, true, 0xffbf76)?;
    lantern.polygon(page, home, 6, 34.0, 0.0, 0xf39b53)?;
    lantern.star(page, point, 5, 25.0, event.elapsed, 0xfff1a1)?;
    let dot = lantern.orbit(point, 28.0, event.elapsed * 2.0);
    lantern.circle(page, dot.x, dot.y, 2.5, 0xffffff)?;
    return lantern.caption(page, 5.0, 1, "STAR CLUB", 0xffffff);
}

fn main() -> result<unit> {
    return lantern.sketch("Badge", 192, 108, draw);
}
```

### `lantern.backdrop`

Cover the frame with a vertical gradient. The colors at the top and bottom use the same RGB notation as `lantern.clear`.

### `lantern.center`

Return a vector halfway across and halfway down the frame. For a 192 × 108 frame this is (96, 54). Odd dimensions give half-pixel coordinates.

### `lantern.pointer`

Return the current mouse or primary touch position as a vector in logical frame coordinates. Check `event.left` for a drag or `event.left_pressed` for the start of one.

### `lantern.orbit`

Return a point at the supplied radius and angle from an origin. Zero radians points right. Positive angles turn clockwise in screen coordinates.

### `lantern.fill_polygon`

Fill a closed outline of 3 to 128 vertices with an opaque color. Concave outlines work. For crossing edges, a pixel center is inside if a ray from it crosses an odd number of edges. Vertices must be finite and within ±16,384 pixels. Drawing clips to the frame.

### `lantern.stroke`

Connect two or more points in order with single-pixel lines. Pass true to join the last point back to the first. Every coordinate is checked before the first line is drawn.

### `lantern.polygon`

Fill a regular polygon with 3 to 128 sides. The radius runs from 0 through 4,096 pixels. The angle sets the direction of the first vertex in clockwise radians from the right.

### `lantern.star`

Fill a star with 3 to 64 tips. Each notch lies at 45 percent of the outer radius. The radius and angle follow the same rules as `lantern.polygon`. Point a tip up with `-math.pi() / 2.0`.

### `lantern.caption`

Center a line of pixel text across the frame with its top at the supplied y coordinate. Scale runs from 1 through 32. Long text wraps to the width of the frame. Use `lantern.label` to choose another typeface, alignment or shadow.

## Draw a burst of light

Drag the fountain across the frame. Change the spread from `1.5` to
`6.0` to send sparks in nearly every direction, or make gravity negative
to send them upwards. Every cycle starts from the same seed.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    art.sketch("Fireflies", 224, 126, |page, e| {
        art.backdrop(page, 0x151431, 0x433260)?;
        let origin = if e.left { art.pointer(e) } else { art.Vec2(112.0, 93.0) };
        let base = art.burst(origin, 0xffdb75, 17);
        let light = art.Burst::{ spread: 1.5, speed: 132.0, gravity: 156.0, ..base };
        let age = (e.elapsed + 0.36) % light.duration;
        art.draw_burst(page, light, age)
    })
}
```

### `lantern.burst`

Start with 18 sparks, a full circle of directions, 0.8 seconds of life
and an RGB color. Use a different seed per event to vary the paths. Keep
the seed for the duration of the effect.

### `lantern.draw_burst`

Draw the trails and round heads at the given age in seconds. Pass
`event.elapsed - started` for a single burst. The call leaves earlier
drawings intact. It draws nothing before the start or at and after the
duration. Invalid settings or positions return an error before drawing.

## Sample a burst

To draw your own particles, take a sample at any time. This example
measures how far a spark falls when gravity is the only force. After the
effect ends, use a stationary point instead.

The [sampler](../../core/lantern/lantern_sparks.rv) runs in the core SDK, the
playground and [synchronous hosts](../embedded.md). It needs no window.
[Sky Parade](../index.html#play/parade) uses the positions to draw
longer trails and add a white highlight to every fourth spark.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let origin = lantern.Vec2(10.0, 20.0);
    let fall = lantern.Burst(origin, 0x80ffdd, 5, 3, 1.0, 0.0, 80.0, 0.0, 0.0, 2.0);
    let still = lantern.Spark(origin, origin, 1.0);
    for age in [0.0, 0.5, 1.0] {
        let group = lantern.sparks(fall, age)?;
        let point = option_unwrap_or(list_first(group), still);
        print(f"{list_len(group)} sparks at y={point.position.y:.1}");
    }
    ok(())
}
```

```text
3 sparks at y=20.0
3 sparks at y=30.0
0 sparks at y=20.0
```

### `lantern.Burst`

Construct [all settings](../api-types.md#lanternburst) in field order.
Use 0 to 256 sparks, a positive duration in seconds, a nonnegative
speed, a spread of 0 to 2π radians and a radius greater than zero and
at most 64 pixels. A spread of zero aims every particle along the
direction. All numbers must be finite.

### `lantern.Spark`

Construct a sample with a position, a trail endpoint and a radius in
pixels. Use a position equal to the tail for a stationary dot.

### `lantern.sparks`

Compute a fresh list of [sparks](../api-types.md#lanternspark) from the
settings and age. Sample in any order. The particle at a given index
follows the same path when you rewind. The list is empty outside the
effect's lifetime. The origin and sampled positions must stay within
±16384 pixels on each axis.

## Float embers over a campfire

A burst ends when the last spark goes out. For a fire that keeps going,
use an emitter. Drag left or right to change the wind. Change `end_color`
to `0x7799ff` to see where the oldest embers go.

```rustv playground
use lantern as art;
use std math;

fn main() -> result<unit> {
    art.sketch("Night watch", 192, 108, |page, e| {
        art.backdrop(page, 0x0b1534, 0x74456a)?;
        for i in 0..36 {
            let x = math.from_int((i * 71 + 9) % 192);
            let y = math.from_int((i * 17 + 4) % 56);
            art.set(page, x, y, 0xcfcbe3)?;
        }
        for i in 0..12 {
            let x = math.from_int(i * 18);
            art.circle(page, x, 89.0, 20.0 + math.from_int(i * 7 % 19), 0x1d1a38)?;
        }
        art.rect(page, 0.0, 84.0, 192, 24, 0x100e24)?;
        for x in [55.0, 63.0, 130.0, 143.0] {
            art.circle(page, x, 97.0, 2.5, 0x53436c)?;
        }
        art.rounded_rect(page, 69.0, 85.0, 51, 9, 4, 0x672c3c)?;
        art.rounded_rect(page, 76.0, 90.0, 48, 10, 5, 0x381e31)?;
        art.line(page, 82.0, 92.0, 114.0, 92.0, 0x98423b)?;
        for p in [art.Vec2(73.0, 89.0), art.Vec2(119.0, 95.0)] {
            art.circle(page, p.x, p.y, 4.5, 0xd57f52)?;
            art.circle(page, p.x, p.y, 2.5, 0x693030)?;
        }
        let fire = art.Vec2(96.0, 83.0);
        let wind = if e.left { (art.pointer(e).x - fire.x) * 0.4 } else { 7.0 };
        let base = art.emitter(fire, 0xffed85, 215);
        let embers = art.Emitter::{ area: art.Vec2(22.0, 2.0), end_color: 0xb44042,
            velocity: art.Vec2(wind, -54.0), count: 44, radius: 1.5, ..base };
        let flame = art.Emitter::{ area: art.Vec2(28.0, 5.0), duration: 0.6,
            radius: 5.0, count: 60, end_color: 0xed4c28, ..base };
        art.draw_emitter(page, embers, e.elapsed)?;
        art.draw_emitter(page, flame, e.elapsed)?;
        art.glow(page, [art.Light(fire, 53.0, 0xfa5211, 0.74)])
    })
}
```

### `lantern.emitter`

Start a stream at a point with an RGB color and seed. The default
24 particles rise from a six-pixel strip, slow under gravity and shrink
over 1.5 seconds. Edit a copy to change their motion, number or colors.

### `lantern.draw_emitter`

Draw the stream at a time in seconds. Each trail starts at the particle's
position up to 35 milliseconds earlier. A negative time draws nothing.
An invalid setting or sampled position returns an error before drawing.
Moving the origin moves the whole stream. Use the same seed between
frames so each particle follows its path.

## Sample a continuous stream

Use `particles` for custom drawing, such as a sprite at the head of each
trail. This example samples a falling drop, rewinds it and watches its
replacement appear. When the list is empty, use a stationary marker.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let start = art.Vec2(10.0, 8.0);
    let zero = art.Vec2(0.0, 0.0);
    let rain = art.Emitter(start, zero, zero, zero, 80.0, 1.0, 2.0,
                           0xfafafa, 0x735aff, 4, 21);
    let marker = art.Particle(start, start, 1.0, 0xffffff, 0.0);
    for time in [0.5, 0.0, 0.5, 1.0] {
        let drops = art.particles(rain, time)?;
        let p = option_unwrap_or(list_first(drops), marker);
        print(f"phase {p.phase:.1} at y={p.position.y:.1}");
    }
    ok(())
}
```

```text
phase 0.5 at y=18.0
phase 0.0 at y=8.0
phase 0.5 at y=18.0
phase 0.0 at y=8.0
```

### `lantern.Emitter`

Construct [the settings](../api-types.md#lanternemitter) in field order.
`area` gives the width and height of a rectangle centered on `origin`.
A zero size emits from a point. Each axis of `scatter` controls the maximum
change to that axis of `velocity` in either direction. Use nonnegative
dimensions and scatter, a positive lifetime in seconds, a radius in
(0, 64] pixels, two 24-bit RGB colors and 0 to 256 particles. All numeric
fields must be finite.

### `lantern.Particle`

Construct [a sample](../api-types.md#lanternparticle) with a position,
trail endpoint, radius, current RGB color and phase. Phase starts at
zero and approaches one as the particle shrinks and changes color.

### `lantern.particles`

Sample the whole stream without a window, including in a synchronous
host. At time zero the particles already have evenly spaced ages.
Each slot receives a new starting position and velocity when its phase
wraps. Revisit a time to get the same list in the same order. A negative
time returns an empty list. Use a finite time spanning fewer than 2⁶⁴
lifetimes. The origin, heads and tails must stay within ±16384 pixels
on each axis.

## Draw a pixel and keep a copy

Paint a gold pixel at the top left of an offscreen frame. Save a snapshot, dim the frame halfway toward black, then clear it to transparent. The last two hexadecimal digits show the alpha channel. An opaque pixel ends in `FF`.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let frame = lantern.frame(64, 32)?;
    lantern.clear(frame, 0x163451);
    let gold = lantern.rgb(255, 189, 48);
    lantern.set(frame, 0.0, 0.0, gold)?;
    if let some(pixel) = lantern.pixel(frame, 0, 0) { print(f"Original {pixel:08X}"); }
    let saved = lantern.snapshot(frame)?;
    lantern.fade(frame, 0x000000, 0.5)?;
    if let some(pixel) = lantern.pixel(frame, 0, 0) { print(f"Dimmed   {pixel:08X}"); }
    lantern.transparent(frame);
    print(f"Saved    {image_pixel(saved, 0, 0):08X}");
    return ok(());
}
```

```text
Original FFBD30FF
Dimmed   7F5E18FF
Saved    FFBD30FF
```

Change the fade amount to `1.0`. The middle line becomes `Dimmed   000000FF`. The snapshot still contains the original gold pixel.

### `lantern.frame`

Allocate an offscreen drawing surface. A native frame has sides from 1 through 8,192 pixels with at most 16,777,216 pixels total. The playground allows up to 512 per side. Copies draw on the same surface.

### `lantern.clear`

Fill the whole frame with an opaque `0xRRGGBB` color. This replaces all earlier drawing on that surface.

### `lantern.fade`

Mix each pixel toward a supplied `0xRRGGBB` color and make the result opaque. Use `lantern.fade(page, 0x000000, 0.5)?` to dim a board before drawing a menu. Amounts outside the finite range from zero to one return an error.

### `lantern.rgb`

Pack three unsigned channels as `0xRRGGBB`, capping each channel at 255. Use the resulting integer in Lantern drawing calls.

### `lantern.set`

Draw one opaque pixel at rounded coordinates. Valid coordinates outside the frame are clipped. Native coordinates must be finite and within ±16,384.

### `lantern.pixel`

Read one frame pixel at unsigned column `x` and row `y` as `0xRRGGBBAA`. An out-of-bounds position returns `none()`.

### `lantern.snapshot`

Copy the current pixels into an immutable RustV image. Later edits to any copy of the frame handle leave this image unchanged.

### `lantern.transparent`

Clear every channel to zero, including alpha. Use this before drawing a sprite with transparent margins.

## Build a layered panel

Paint a sky gradient, a dark inset, a translucent highlight and a rounded badge. All calls use a top-left origin with positive y downward. In the playground, inspect the result on the canvas.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let page = lantern.frame(160, 88)?;
    let w = lantern.width(page);
    let h = lantern.height(page);
    lantern.gradient(page, 0.0, 0.0, w, h, 0x243056, 0x6bc5c9)?;
    lantern.rect(page, 16.0, 14.0, 128, 60, 0x17233c)?;
    lantern.outline(page, 16.0, 14.0, 128, 60, 0xd7fafa)?;
    lantern.blend_rect(page, 17.0, 15.0, 126, 24, 0xffffff, 40)?;
    lantern.rounded_rect(page, 54.0, 36.0, 52, 16, 8, 0xffbd30)?;
    return ok(());
}
```

### `lantern.width`

Read the frame’s logical width in pixels before any window scaling.

### `lantern.height`

Read the logical frame height. The last in-bounds row is one less than this value.

### `lantern.gradient`

Fill a rectangle with vertically interpolated RGB colors from top to bottom. Supply valid positive dimensions and finite coordinates.

### `lantern.rect`

Fill an axis-aligned rectangle from its upper-left corner. Extents count pixels. The surface clips drawing outside its edges.

### `lantern.outline`

Draw the border of a rectangle without filling its interior. Position is rounded to pixels and dimensions must be positive.

### `lantern.blend_rect`

Composite an RGB rectangle over the frame with an alpha byte. Zero is transparent, 255 is opaque and a larger value returns an error.

### `lantern.rounded_rect`

Fill a rectangle with rounded corners. The radius is clamped to half the shorter side. A zero radius produces square corners.

## Sketch a landscape

Draw the sun and a pair of clouds, then cover the sun’s lower edge with a triangular mountain. Use thick strokes for the clouds and a one-pixel line for the horizon. Finish with a small translucent label. Draw the shadow first so it sits behind the text.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let frame = lantern.frame(160, 96)?;
    lantern.clear(frame, 0xef9372);
    lantern.circle(frame, 97.0, 38.0, 21.0, 0xffeaa6)?;
    lantern.line_thick(frame, 16.0, 27.0, 36.0, 27.0, 5.0, 0xffd7ad)?;
    lantern.line_thick(frame, 31.0, 19.0, 51.0, 19.0, 3.0, 0xffd7ad)?;
    let a = lantern.Vec2(8.0, 80.0);
    let b = lantern.Vec2(70.0, 21.0);
    let c = lantern.Vec2(152.0, 80.0);
    lantern.triangle(frame, a, b, c, 0x23324d)?;
    lantern.line(frame, 0.0, 81.0, 159.0, 81.0, 0xffeaa6)?;
    lantern.rounded_shadow(frame, 108.0, 9.0, 44, 16, 6, 4, 0x361931, 110)?;
    lantern.blend_rounded_rect(frame, 108.0, 9.0, 44, 16, 6, 0x23324d, 192)?;
    lantern.rounded_outline(frame, 108.0, 9.0, 44, 16, 6, 0xffd7ad)?;
    lantern.text(frame, 118.0, 13.0, 1, "DUSK", 0xffeaa6)?;
    return ok(());
}
```

Change the end of the first stroke from `36.0` to `16.0`. The endpoints now coincide and the cloud becomes a dot. Set its width to `0.0` to hide it.

### `lantern.blend_rounded_rect`

Fill a rounded rectangle with a color and an alpha from 0 to 255. Zero leaves the frame unchanged. The radius is capped at half the shorter side.

### `lantern.rounded_outline`

Trace the edge of a rounded rectangle in one logical pixel. Use the same position, dimensions and radius as the fill.

### `lantern.rounded_shadow`

Draw a drop shadow around a panel. Supply the position, dimensions, corner radius, spread in pixels, color and peak alpha. The spread ranges from 0 to 16 and alpha from 0 to 255. Draw the shadow before the panel.

### `lantern.circle`

Draw a filled circle around a floating-point center. The radius must be finite and between 0 and 4,096 pixels on the native engine.

### `lantern.triangle`

Fill the area between three `lantern.Vec2` vertices. Invalid coordinates or a native bounding box over 16 megapixels return errors.

### `lantern.line`

Draw a one-pixel line between the rounded endpoints. Parts outside the frame are clipped.

### `lantern.line_thick`

Draw an antialiased stroke with round caps. For example, `lantern.line_thick(page, 8.0, 12.0, 64.0, 60.0, 6.0, 0xffffff)?` draws a six-pixel white line. The width may be fractional, from zero to 4,096 pixels. A zero width leaves the frame unchanged. Identical endpoints draw a disk with half the specified width as its radius.

## Fit a title and a caption

Measure the title before centering it. Configure a wrapped caption in a separate style, then use that same style for both measuring and drawing. The caption’s width defines its alignment column.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let page = lantern.frame(240, 96)?;
    lantern.clear(page, 0x15213d);
    let size = lantern.measure("HARBOR", 2)?;
    lantern.text(page, (240.0 - size.x) / 2.0, 12.0, 2, "HARBOR", 0xffce77)?;
    let mut style = lantern.typeface("ui", 1);
    style.width = 200;
    style.align = "center";
    style.shadow = some(0x080f21);
    let caption = "The last ferry leaves at sunset";
    let box = lantern.measure_label(caption, style)?;
    print(f32_text(box.y));
    lantern.label(page, 20.0, 42.0, caption, 0xf8f5e7, style)?;
    return ok(());
}
```

```text
11.0
```

### `lantern.measure`

Return a pixel-font string’s dimensions as a vector with width `x` and height `y`. Use a scale from 1 through 32 and up to 65,536 bytes of text.

### `lantern.text`

Draw a string with the built-in pixel font at an integer scale. Use the same scale and value as `lantern.measure`. Unsupported scale or excessive text length gives an error.

### `lantern.typeface`

Create editable text settings for `pixel`, `ui`, `readable` or `comfortable`. Set `width`, `align`, `letter_spacing`, `line_spacing` and optional `shadow` before measuring. Validation occurs when measuring or drawing.

### `lantern.measure_label`

Compute the bounds of a styled label using its font, scale, wrapping and spacing. Unknown fonts or alignment, width above 8,192 or spacing above 64 produces an error.

### `lantern.label`

Paint a string with the specified style, position and RGB color. A positive width enables word wrapping and `left`, `center` or `right` alignment. A zero width disables wrapping.

## Draw a proportional label in a cell

With the [Lantern SDK](../lantern.md#build-the-development-sdk), put a trusted TrueType or OpenType font in a scratch directory as `table.ttf` and run the example there. Open `label.png` to see the result. The printed width depends on the font.

```rustv
use lantern;
use std fs;

fn main() -> result<unit> {
    let bytes = fs.read_bounded(path("table.ttf"), 33554432)?;
    let fallback = path("fallback.ttf");
    let face = if lantern.font_stack_supported() && fs.exists(fallback)? {
        lantern.font_stack([bytes, fs.read_bounded(fallback, 33554432)?])?
    } else { lantern.font(bytes)? };
    let title = "Order number";
    let size = lantern.font_measure(face, 15.0, title)?;
    let frame = lantern.frame(180, 36)?;
    lantern.clear(frame, 0x132539);
    lantern.font_draw(frame, face, 8.0, 7.0, 164, 22, 15.0, title, 0xffca61)?;
    lantern.texture_save_png(lantern.snapshot(frame)?, "label.png");
    print(f32_text(size.x));
    return ok(());
}
```

Change the cell width from `164` to `40` and run again. The measured width stays the same while the drawing clips at the right edge of the cell.

To try a fallback, put another font named `fallback.ttf` beside the primary face and change the title to text with a glyph missing from the first font. The example uses both faces when the SDK supports font stacks.

To bundle a font with a game, use `embed_bytes("table.ttf")`. Parse it once and keep the face in the game state so every frame can reuse the glyph cache.

### `lantern.font`

Parse font bytes into a reusable `lantern.Font`. Empty data, invalid fonts and files larger than 32 MiB return errors.

### `lantern.font_stack_supported`

Check whether this SDK was built with the LanternEngine fallback font API. Older engine revisions accept one face.

### `lantern.font_stack`

Parse an ordered list of one to eight fonts, up to 32 MiB per face and 64 MiB in total. For example, use `lantern.font_stack([regular, cjk])?` to fill gaps in a Latin face with Chinese, Japanese and Korean glyphs. The primary face sets the baseline and line spacing. The renderer selects glyphs by Unicode scalar and does not shape complex scripts. Missing glyphs in every face use the primary font’s replacement symbol. A stack with multiple faces requires `lantern.font_stack_supported()`.

### `lantern.font_measure`

Measure a label using the face and an em size in pixels. The returned vector gives width in x and height in y. A label can have up to 65,536 UTF-8 bytes. The font size must be finite and between 1 and 256 inclusive.

### `lantern.font_draw`

Draw antialiased text at a top-left origin, clipped to the supplied width and height. Coordinates are logical pixels. The same size and byte limits apply as for measurement. The rectangle uses the frame dimension limits. Additional frame clipping still applies.

## Keep the caret visible in a narrow field

Use the same `table.ttf` as in the previous example. The selection ends at the final letter. Try a smaller width to see the start of the line scroll out of view. The program prints the scalar position of a click 20 pixels from the left edge of the text.

```rustv
use lantern;
use std editing;
use std fs;
use std math;

fn main() -> result<unit> {
    let face = lantern.font(fs.read_bounded(path("table.ttf"), 33554432)?)?;
    let line = editing.select("Departure from Central Station", 23, ~0);
    let layout = if line.value == "" {
        lantern.LineLayout("", 0, 0, 0, 0)
    } else {
        lantern.line_layout(face, 16.0, line, 126)?
    };
    let frame = lantern.frame(152, 40)?;
    lantern.clear(frame, 0x142538);
    if layout.left < layout.right {
        lantern.rect(frame, 12.0 + math.from_int(layout.left), 8.0,
                     layout.right - layout.left, 24, 0x36587c)?;
    }
    lantern.font_draw(frame, face, 12.0, 9.0, 126, 23, 16.0, layout.visible, 0xffffff)?;
    lantern.rect(frame, 12.0 + math.from_int(layout.caret_x), 8.0, 1, 24, 0xffca61)?;
    lantern.texture_save_png(lantern.snapshot(frame)?, "field.png");
    print(int_text(lantern.line_index(face, 16.0, layout, 20)?));
    return ok(());
}
```

### `lantern.LineLayout`

The visible text starts at scalar `start` of the full value. The caret and the two selection edges are pixel offsets from the left edge of the drawn text. Equal edges mean that no selection is visible. Use the layout returned by `lantern.line_layout` for drawing and pointer input.

### `lantern.line_layout`

Fit an [editing line](editing.md) to a pixel width. The visible range always contains the caret. Its start moves when the prefix no longer fits. The same byte and size limits apply as for `lantern.font_measure`. Draw the selection first, the visible text second and the caret last.

### `lantern.line_index`

Use the face, size and layout you just drew. Pass the horizontal distance from the text origin in logical pixels, clamped to zero on the left. The result is the nearest scalar position in the full text. Clicks past the right edge select the end of the visible range. For a Shift-click keep your original anchor and move only the caret.

## Light a night garden

Two hanging lamps light the same garden in different colors. Draw the
scenery first, then apply `illuminate` to let each flower reflect the
nearby lights. Add a smaller glow over the glass. Set the final three
arguments to `grade` to `1.0, 0.0, 0.0` to compare the original colors.

```rustv playground
use lantern as art;
use std math;

fn main() -> result<unit> {
    let page = art.frame(224, 128)?;
    art.gradient(page, 0.0, 0.0, 224, 128, 0x394765, 0xbbdee6)?;
    for i in 0..46 {
        let x = math.from_int((i * 71 + 9) % 224);
        let y = math.from_int((i * 29 + 8) % 84);
        art.set(page, x, y, 0xe7ffff)?;
    }
    for i in 0..12 {
        let x = math.from_int(i * 21);
        art.circle(page, x, 104.0, 26.0 + math.from_int(i % 4) * 4.0, 0x2e7483)?;
    }
    art.rect(page, 0.0, 86.0, 224, 42, 0x1d524a)?;
    for i in 0..48 {
        let x = 3.0 + math.from_int((i * 83 + 11) % 218);
        let y = 78.0 + math.from_int((i * i * 13 + i * 7) % 41);
        art.line(page, x, y, x + 2.0, y + 14.0, 0x76be77)?;
        art.circle(page, x + 3.0, y + 8.0, 2.0, 0x80c098)?;
        art.circle(page, x, y, 2.5, if i % 3 == 0 { 0xffbed1 } else { 0xfef5a4 })?;
        art.set(page, x, y, 0xff9419)?;
    }
    let gold = art.Vec2(60.0, 45.0);
    let mint = art.Vec2(160.0, 61.0);
    for p in [gold, mint] {
        art.line(page, p.x, 0.0, p.x, p.y, 0x10263e)?;
        art.rounded_rect(page, p.x - 11.0, p.y - 12.0, 23, 25, 8, 0xfff8db)?;
        for band in 0..3 {
            let y = p.y - 6.0 + 6.0 * math.from_int(band);
            art.line(page, p.x - 10.0, y, p.x + 10.0, y, 0x936657)?;
        }
        art.rect(page, p.x - 7.0, p.y - 15.0, 15, 4, 0x253548)?;
        art.rect(page, p.x - 7.0, p.y + 11.0, 15, 4, 0x253548)?;
        art.line(page, p.x, p.y + 15.0, p.x, p.y + 21.0, 0xff9250)?;
    }
    let lamps = [art.Light(gold, 78.0, 0xffac57, 1.5),
                 art.Light(mint, 68.0, 0x52ffda, 1.35)];
    art.illuminate(page, 0x745795, lamps)?;
    art.glow(page, [art.Light(gold, 27.0, 0xffbb57, 0.48),
                    art.Light(mint, 26.0, 0x52f6eb, 0.44)])?;
    art.grade(page, 1.05, 0.48, 0.08)?;
    return ok(());
}
```

### `lantern.Light`

Describe a [point light](../api-types.md#lanternlight) with a center in
logical pixels, a radius from 0.125 to 16,384, an RGB color and an
intensity from 0 to 4. Each coordinate must be within ±16,384. Intensity
falls smoothly to zero at the radius. Use a list of up to 64 lights per
pass. The order of the lights does not affect the result.

### `lantern.illuminate`

Multiply each pixel by the sum of the ambient RGB and the lights at its
position. Use black for darkness outside the lights. White ambient with
an empty light list preserves the original colors. A black surface stays
black even under a bright light.

### `lantern.glow`

Add light to the existing colors, including black. Use this for a flame,
a halo or a trail. Draw multiple lights in one call to scan the frame
once. Light passes preserve alpha, so start with an opaque background
to make a glow visible everywhere.

### `lantern.grade`

Set saturation from 0 (grayscale) through 1 (original) to 2 (extra vivid).
Choose a vignette from 0 to 1 to darken the corners and a scanline strength
from 0 to 1 to darken alternate logical rows. Apply this before drawing
text to keep the text crisp. All three operations validate their arguments
before changing any pixels.

## Recolor a sprite with a fragment shader

Give a moth a second wing pattern. The callback leaves transparent pixels
and the dark body alone. It paints a stripe across both wings, then copies
each pixel’s original alpha into the result. Change `stripe` to try your
own colors.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let moth = lantern.pixel_art([
        "..0...0..",
        "11.0.0.11",
        "121101121",
        "111101111",
        ".1100011.",
        ".2100012.",
        "..1.0.1.."
    ], [0x332552, 0xfcaf60, 0xffedaf])?;
    let stripe = 0xff85ad;
    let dusk = lantern.shade(moth, |x, y, rgba| {
        if (rgba & 255) == 0 || (rgba >> 8) == 0x332552 { return rgba; }
        let rgb = if y == 3 || x == 1 || x == 7 { stripe } else { 0x9c79ec };
        return (rgb << 8) | (rgba & 255);
    })?;
    let page = lantern.frame(168, 80)?;
    lantern.clear(page, 0x19233f);
    lantern.stamp(page, lantern.sprite(moth), 12.0, 15.0, 7)?;
    lantern.stamp(page, lantern.sprite(dusk), 93.0, 15.0, 7)?;
    return ok(());
}
```

### `lantern.shade`

Create a new image by calling `fragment(x, y, rgba)` once per pixel, left
to right across each row from the top. Read neighboring pixels from the
unchanged source with `image_pixel`. Return a color in `0xRRGGBBAA` form.
A larger value stops the operation and returns an error. Each side must
be 1 to 512 pixels. This CPU shader runs RustV code, so prepare variants
once and reuse the sprites when drawing a game.

## Turn a pixel grid into a sprite

Write a star as rows of palette indices. A dot marks a transparent pixel.
Enlarge it twelve times, then place a tiny copy above the boat from
[Star Ferry](../index.html#play/ferry). The example includes the PNG.
Add a ripple under the boat with three RGBA pixels. The last byte of
each pixel controls its opacity. Try changing the middle pixel's
`00` alpha to `ff` to connect the two dashes.
Freeze the whole scene and use it twice in a taller frame.

```rustv playground assets=ferry
use lantern;

fn sky(int x, int y) -> int {
    return if (x + y) % 2 == 0 { 0x192746ff } else { 0x213458ff };
}

fn main() -> result<unit> {
    let art = lantern.pixel_art([".0.", "010", ".0."], [0xf3b842, 0xffefc2])?;
    let star = lantern.sprite(art);
    let boat = lantern.decode_sprite(embed_bytes("ferry/boat.png"))?;
    let ripple = lantern.rgba_sprite(3, 1, hex"88deffff88deff0088deff99")?;
    let page = lantern.frame(96, 56)?;
    let backdrop = lantern.sprite(lantern.pattern(12, 7, sky)?);
    lantern.stamp(page, backdrop, 0.0, 0.0, 8)?;
    lantern.stamp(page, star, 12.0, 10.0, 12)?;
    lantern.draw_centered(page, star, lantern.Vec2(72.0, 14.0))?;
    lantern.draw_centered(page, boat, lantern.Vec2(72.0, 33.0))?;
    lantern.stamp(page, ripple, 66.0, 46.0, 4)?;
    let scene = lantern.freeze(page)?;
    let card = lantern.frame(96, 112)?;
    lantern.stamp(card, scene, 0.0, 0.0, 1)?;
    lantern.blit(card, scene, 0.0, 56.0, 96, 56)?;
    let size = lantern.sprite_size(star);
    print(f32_text(size.x));
    return ok(());
}
```

```text
3.0
```

### `lantern.pixel_art`

Convert a rectangular grid of hexadecimal marks to an RGBA image with 1 through 16 RGB palette entries. Dots and spaces stay transparent. Each side must be 1 through 512 pixels. Uneven rows and unavailable colors fail.

### `lantern.pattern`

[Generate an image one pixel at a time](../lantern-assets.md#weave-a-tile-with-a-callback). For each row from top to bottom, `ink(x, y)` receives columns from left to right. Return `0xRRGGBBAA` with the alpha byte last. The sides must each be 1 through 512 pixels. A larger color than `0xffffffff` stops the operation.

### `lantern.rgba_sprite`

[Create a sprite from raw RGBA rows](../lantern-assets.md#make-a-sprite-from-bytes) without keeping an image handle. Start at the top left, with exactly four bytes per pixel. The sprite keeps its own pixels when the buffer changes. Try [Aurora Post](../index.html#play/aurora) to replace strips with `sdl.update_pixels` and refresh only after a turn.

### `lantern.decode_sprite`

[Load a sprite from bytes](../lantern-assets.md#load-files-at-startup) with `lantern.decode_sprite(embed_bytes("ferry/boat.png"))?`. This returns an error if decoding fails. PNG, BMP and QOI work in the playground and on the desktop. Load the sprite once and reuse it across frames.

### `lantern.sprite`

Prepare an immutable image for repeated alpha-aware drawing. The sprite stores the original dimensions.

### `lantern.freeze`

Copy the pixels of a frame into a reusable sprite. Later drawings on the source leave the sprite unchanged. In the playground this works at the full canvas size and uses no image handles. Use it to prepare a background or [repaint a tile map](#pick-and-paint-a-tile) after a move.

### `lantern.stamp`

Draw a sprite from the upper left at integer zoom. A zoom of 1 preserves the native size. A zoom of 3 turns each pixel into a three-by-three square. Zero and sizes beyond the drawing limits return an error.

### `lantern.blit`

Draw a sprite at an upper-left position scaled to the specified pixel dimensions. Transparent pixels let the background show through. Invalid coordinates or extents cause an error.

### `lantern.draw_centered`

Draw at the sprite’s native size around a `lantern.Vec2` center. For odd dimensions the center pixel lands on the supplied point.

### `lantern.sprite_size`

Return the original sprite width and height as the `x` and `y` components of a vector.

## Queue a landing animation

Let a character land on frames 3 and 4, then return to breathing on
frames 0, 1 and 2. Change the step from 0.25 to 0.75 seconds and check
where the breathing cycle starts.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let idle = art.Animation("breathe", [0, 1, 2, 1], 4.0, true);
    let land = art.Animation("land", [3, 4], 4.0, false);
    let bank = art.animator([idle, land])?;
    let start = art.play_animation(bank, "land")?;
    let mut pose = art.queue_animation(start, "breathe")?;
    for i in 0..4 {
        print(f"{pose.clip.name} {pose.frame}");
        pose = art.advance_animation(pose, 0.25)?;
    }
    let first = art.restart_animation(pose);
    let copy = art.Animator(first.clips, first.clip, first.frame, first.position,
                            first.next, first.finished, first.looped);
    print(f"Back to frame {copy.frame}");
    return ok(());
}
```

```text
land 3
land 4
breathe 0
breathe 1
Back to frame 0
```

### `lantern.Animation`

Give a [clip](../api-types.md#lanternanimation) a unique name, a list of
zero-based sheet indices, a rate in frames per second and a repeat flag.
Repeat an index to hold a pose for an extra beat.

### `lantern.animator`

Check the names, nonempty frame lists and positive finite rates. Start
the first clip. Keep the returned controller between ticks.

### `lantern.Animator`

Reconstruct a [controller](../api-types.md#lanternanimator) from all its
fields. Use `animator` to create and validate a fresh one.

### `lantern.play_animation`

Switch to a named clip and clear the queue. Choosing the active clip
preserves its progress and queue. An unknown name returns an error.

### `lantern.restart_animation`

Go to the first pose of the current clip. Clear the queue and both flags.

### `lantern.queue_animation`

Schedule one successor for the end of the current cycle. A new request
replaces the pending choice. If the current clip has finished, the next
one starts immediately. An unknown name returns an error.

### `lantern.advance_animation`

Advance by finite nonnegative seconds, carrying leftover time into a
queued clip. One-shot clips hold the last pose with `finished` set.
Repeating clips set `looped` on steps that wrap at least once.

## Choose poses from a sheet

Try [animating a crab](../lantern-sketch.md#animate-a-pair-of-claws) to paint one pose at a time, play the animation and export a complete sheet in **Sprites**.

Create two three-by-three cells on one sheet. At two frames per second, 0.6 seconds selects the second cell. Display that pose and its horizontal reflection side by side.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let art = lantern.pixel_art(["0...0.", "00..00", "0...0."], [0x70d6bd])?;
    let poses = lantern.sheet(lantern.sprite(art), 2, 1)?;
    let pose = lantern.animate(poses, 0.6, 2.0)?;
    let mirror = lantern.flip_sprite(pose, true, false);
    let frame = lantern.frame(104, 56)?;
    lantern.clear(frame, 0x142235);
    lantern.blit(frame, pose, 8.0, 8.0, 40, 40)?;
    lantern.blit(frame, mirror, 56.0, 8.0, 40, 40)?;
    return ok(());
}
```

### `lantern.sheet`

Split a sprite into equal cells, reading left to right and then top to bottom. Columns and rows must divide the image exactly and yield 1 through 4,096 cells.

### `lantern.animate`

Select a looping pose using elapsed seconds and frames per second. The list must be nonempty. Elapsed time must be finite and nonnegative and the rate finite and positive.

### `lantern.flip_sprite`

Return a reflected copy of a sprite. The first flag reverses columns and the second reverses rows. Both can be set together.

## Draw the current pose

Switch costumes by changing the sheet. The animation keeps its time.
Try choosing frame 2 to see how a missing pose is reported.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let pixels = art.pixel_art([".0..0.", "000.1.", ".0..1."], [0xffed93, 0xff8762])?;
    let sheet = art.sheet(art.sprite(pixels), 2, 1)?;
    let start = art.animator([art.Animation("spark", [0, 1], 2.0, true)])?;
    let pose = art.advance_animation(start, 0.5)?;
    let page = art.frame(112, 64)?;
    art.clear(page, 0x252448);
    art.blit(page, art.animation_sprite(start, sheet)?, 8.0, 8.0, 48, 48)?;
    art.blit(page, art.animation_sprite(pose, sheet)?, 56.0, 8.0, 48, 48)?;
    return ok(());
}
```

### `lantern.animation_sprite`

Look up the controller's zero-based sheet index. An out-of-range
frame returns an error. [Queue a landing animation](#queue-a-landing-animation)
to move between clips.

## Move a point in two dimensions

Subtract positions to obtain a displacement vector. Its length is five for this three-by-four triangle. Normalize the displacement, multiply by two and add the step to the starting position.

```rustv playground
use lantern;

fn main() {
    let start = lantern.Vec2(1.0, 1.0);
    let target = lantern.Vec2(4.0, 5.0);
    let delta = lantern.sub(target, start);
    let step = lantern.scale(lantern.normalize(delta), 2.0);
    let next = lantern.add(start, step);
    print(f32_text(lantern.length(delta)));
    print(f32_text(lantern.distance(next, target)));
}
```

```text
5.0
3.0
```

### `lantern.Vec2`

Construct a two-component vector or point from `f32` coordinates. Read the components through `x` and `y`.

### `lantern.sub`

Subtract the second vector from the first component by component. For a displacement use destination minus origin.

### `lantern.normalize`

Return a unit direction with the original orientation. A vector of length at most 0.000001 produces the zero vector.

### `lantern.scale`

Multiply both coordinates by the same scalar. Negative factors reverse direction.

### `lantern.add`

Add corresponding components to return a new vector. Adding a displacement to a position moves the point.

### `lantern.length`

Compute the Euclidean magnitude of a two-dimensional vector.

### `lantern.distance`

Return the straight-line distance between two points, equal to the length of their difference.

## Constrain motion and detect contact

Filter stick drift, cap movement, then advance toward a target without overshooting. A point at the midpoint of the line between these two centers is exactly two units from either end.

```rustv playground
use lantern;

fn main() {
    let a = lantern.Vec2(0.0, 0.0);
    let b = lantern.Vec2(4.0, 0.0);
    let input = lantern.dead_zone(lantern.Vec2(0.8, 0.0), 0.2);
    let speed = lantern.limit_length(input, 0.5);
    let next = lantern.move_toward(a, b, lantern.length(speed));
    print(f32_text(next.x));
    let middle = lantern.lerp(a, b, 0.5);
    if lantern.circles_touch(a, 1.0, middle, 1.0) { print("Touching"); }
}
```

```text
0.5
Touching
```

### `lantern.dead_zone`

Filter a two-axis controller vector by radial distance and rescale remaining travel to the unit circle. The inner radius is clamped between zero and 0.95. A NaN radius uses 0.18.

### `lantern.limit_length`

Shorten a vector to at most `maximum` while preserving direction. Shorter vectors pass through unchanged. A nonpositive maximum gives zero.

### `lantern.move_toward`

Advance from the first point toward the second by at most `step`. A nonpositive step keeps the starting point. A sufficiently large step lands exactly at the destination.

### `lantern.lerp`

Interpolate corresponding coordinates by a fraction. Zero selects the first point, one selects the second and values outside this range extrapolate.

### `lantern.circles_touch`

Test whether two circles overlap or touch, including exact tangency. Any negative radius makes the result false.

## Keep a map under the pointer

Imagine a map 60 units wide on a panel 120 pixels wide. A tower at (10, 0)
appears under your pointer. Zoom in and turn the map a quarter turn, then
drag it eight pixels right and four up. Where is the tower now?

```rustv playground
use lantern as art;
use std math;

fn main() -> result<unit> {
    let map_area = art.Rect2(-30.0, -20.0, 60.0, 40.0);
    let panel = art.Rect2(10.0, 10.0, 120.0, 80.0);
    let some(view) = art.fit_camera(map_area, panel) else { return err("empty map"); };
    let pointer = art.Vec2(90.0, 50.0);
    let tower = art.screen_to_world(view, pointer);
    print(f"Tower at {tower.x:.0}, {tower.y:.0}");

    let closer = art.zoom_at(view, pointer, 2.0);
    let turned = art.turn_at(closer, pointer, math.pi() * 0.5);
    let pin = art.world_to_screen(turned, tower);
    print(f"Under the pointer at {pin.x:.0}, {pin.y:.0}");
    let moved = art.pan_camera(turned, art.Vec2(8.0, -4.0));
    let pixel = art.world_to_screen(moved, tower);
    print(f"After dragging to {pixel.x:.0}, {pixel.y:.0}");

    let level = art.focus_camera(moved, moved.anchor, 2.0, 0.0);
    if let some(area) = art.camera_bounds(level, panel) {
        print(f"Visible area {area.width:.0} by {area.height:.0}");
    }
    let custom = art.Camera2(tower, view.anchor, 3.0, 0.0);
    if !art.camera_valid(custom) { return err("bad camera"); }
    return ok(());
}
```

```text
Tower at 10, 0
Under the pointer at 90, 50
After dragging to 98, 46
Visible area 60 by 40
```

Try changing the zoom factor to `3.0`. The tower stays under the pointer.
Now pass `view.anchor` to `zoom_at` and see the difference.

### `lantern.Camera2`

Place a world `target` at an `anchor` in frame pixels. The zoom is the number
of pixels per world unit. The angle turns the image clockwise in radians.
A camera transforms points. Drawing coordinates and the frame stay under
your control, so a score or menu can stay still while the map moves.

### `lantern.camera_valid`

Check that the zoom is positive and every component is finite. A transform
with an invalid camera returns its input point. Camera adjustments keep
the old view if a change would make the camera invalid.

### `lantern.fit_camera`

Center the world rectangle in a screen rectangle. Scale both axes equally
to fit the entire world. Unused space is split between opposite sides.
Return `none()` for an invalid rectangle or unrepresentable zoom.

### `lantern.world_to_screen`

Convert a world position to frame pixels for drawing. Multiply world
lengths such as a circle's radius by `view.zoom` to scale them too.

### `lantern.screen_to_world`

Undo the camera's translation, rotation and zoom. Pass `lantern.pointer(event)`
to find the world point under the pointer. Keep hit tests and map geometry
in world units.

### `lantern.pan_camera`

Drag the image by a displacement in frame pixels. Positive X moves the
image right and positive Y moves it down, even on a rotated map.

### `lantern.zoom_at`

Multiply the zoom by a positive factor around a pivot in frame pixels.
Use `2.0` to double the size or `0.5` to halve it.

### `lantern.turn_at`

Add a clockwise angle in radians around a pivot in frame pixels.

### `lantern.focus_camera`

Set the zoom and angle together while keeping a chosen screen point
pinned to the same world position. Use it for a pinch and turn in one
gesture. The camera's anchor stays in place.

### `lantern.camera_bounds`

Return the axis-aligned world rectangle around all four screen corners.
Use it to narrow the range of tiles to draw. A rotated view may include
extra tiles near the corners. Return `none()` for invalid inputs or
bounds that cannot be represented as a rectangle.

## Draw a sprite through a camera

Hold the pointer down to zoom in on a rotating stamp. Move over the
stamp to light up its background. The same rectangle places the image
and tests the pointer, even when the stamp is upside down.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let pixels = art.pixel_art([
        "..000..",
        ".01110.",
        "0111210",
        "0122210",
        ".01110.",
        "..000..",
    ], [0xff965c, 0xffdd81, 0x983953])?;
    let stamp = art.sprite(pixels);
    let area = art.Rect2(-21.0, -18.0, 42.0, 36.0);
    return art.sketch("Zoom", 192, 108, |p, e| {
        let scale = if e.left { 1.8 } else { 1.0 };
        let view = art.Camera2(art.Vec2(0.0, 0.0), art.center(p), scale, e.elapsed);
        let point = art.screen_to_world(view, art.pointer(e));
        art.clear(p, if art.rect_contains(area, point) { 0x316464 } else { 0x211c48 });
        return art.draw_world(p, stamp, view, area);
    });
}
```

### `lantern.draw_world`

Project a world rectangle through a 2D camera and paint a sprite across
its four corners. The original image stays available for the next frame.
An invalid camera or rectangle returns an error. In [Moon Lens](../index.html#play/lens),
notice how the moons grow while the viewfinder stays still.

## Pick a button on a shared edge

Two buttons share an edge at x = 40. A tap there belongs to the second
button. A ball rolling along that edge touches both.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let a = art.Rect2(0.0, 0.0, 40.0, 20.0);
    let b = art.translate_rect(a, art.Vec2(40.0, 0.0));
    if !art.rect_valid(a) { return err("button has no area"); }
    let tap = art.Vec2(40.0, 10.0);
    print(f"Picked {art.rect_contains(a, tap)} {art.rect_contains(b, tap)}");
    print(f"Center {art.rect_center(b).x:.0}");
    let ball = art.Vec2(43.0, 10.0);
    print(f"Touching {art.circle_touches_rect(ball, 3.0, a)}");
    let moved = art.translate_rect(b, art.Vec2(-8.0, 0.0));
    if let some(part) = art.rect_overlap(a, moved) {
        print(f"Overlap {part.width:.0} by {part.height:.0}");
    }
    return ok(());
}
```

```text
Picked false true
Center 60
Touching true
Overlap 8 by 20
```

Change the tap to `art.Vec2(39.0, 10.0)`. The first line changes to `Picked true false`. Now reduce the ball's radius from `3.0` to `2.0`. The ball is still inside the second button, but it no longer reaches the first.

### `lantern.Rect2`

Describe a screen rectangle by its left edge, top edge, width and height.
Use the same units as your pointer or moving object.

### `lantern.rect_valid`

Check for finite edges and positive area. A tiny width that rounds away
when added to a very large x coordinate fails this check.

### `lantern.translate_rect`

Return a rectangle moved by a vector. Its width and height stay the same.

### `lantern.rect_center`

Return the midpoint as a `lantern.Vec2`. Use it to position a centered sprite.

### `lantern.rect_contains`

Test a point against a valid rectangle. Include the top and left edges
and exclude the bottom and right. For a live pointer, pass `lantern.pointer(event)`.

### `lantern.circle_touches_rect`

Test a disk against all four sides and corners. Tangency counts. A negative
radius, nonfinite coordinate or invalid rectangle returns false.

### `lantern.rect_overlap`

Return the shared area of two rectangles. Invalid rectangles, a shared edge
or a single shared corner give `none()`.

## Stop a sprite at a thin wall

The sprite moves 128 pixels to the right in one update. Checking its
destination alone would miss the wall. Trace the movement to find the
impact, then compare a bounce with a slide.

For a moving example, try [Lily Lights](../index.html#play/lily) and
[see how the frog lands](../lantern-sketch.md#jump-to-a-firefly).

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let body = art.Rect2(0.0, 0.0, 4.0, 4.0);
    let wall = art.Rect2(20.0, 0.0, 1.0, 64.0);
    let step = art.Vec2(128.0, 8.0);
    let some(hit) = art.sweep_rect(body, step, wall) else { return err("miss"); };
    let overlap = art.SweepHit2(0.0, art.Vec2(0.0, 0.0));
    if hit == overlap { return err("move the sprite out of the wall first"); }
    let contact = art.translate_rect(body, art.scale(step, hit.fraction));
    print(f"Contact {contact.x:.0} {contact.y:.0}");
    let bounce = art.reflect(step, hit.normal);
    let slide = art.clip_rect(body, step, [wall]);
    print(f"Bounce {bounce.x:.0} {bounce.y:.0}");
    print(f"Slide {slide.x:.0} {slide.y:.0}");
    let block = art.extrude_rect(wall, 0.0, 6.0);
    print(f"Depth {block.max.z:.0}");
    return ok(());
}
```

```text
Contact 16 1
Bounce -128 8
Slide 16 8
Depth 6
```

Move the wall from x = 20 to x = 36. The sprite's right edge starts at x = 4, so it travels 32 pixels before contact. That takes a quarter of the step. Compare the y coordinate at impact (2) with the full slide (8).

### `lantern.sweep_rect`

Trace one straight move. The first blocking contact gives a hit with a
fraction from zero through one. Travel along an edge or away from it
freely. Corner ties use x first. Invalid rectangles, nonfinite motion and
clear paths give `none()`.

### `lantern.SweepHit2`

The fraction of the move before contact and the outward normal of the wall.
Overlapping rectangles start with fraction zero and a zero normal.

### `lantern.reflect`

Reflect a velocity across a surface given its normal. Any finite nonzero
normal works. A zero or nonfinite normal leaves the velocity unchanged.

### `lantern.clip_rect`

Get the allowed displacement among several walls, resolving x before y.
Pass it to `lantern.translate_rect` to slide along obstacles. Invalid walls
are ignored. An invalid body or nonfinite movement gives a zero vector.

### `lantern.extrude_rect`

Extend a rectangle into a [3D box](#test-a-point-against-a-box) from
`z` to `z + depth`. Use a positive depth for a solid wall.

## Slide or bounce through a frame

A four-pixel ball starts at x = 0 and moves right at 64 pixels per second.
It takes a quarter of a second to reach the wall. At half its original
horizontal speed it can travel 24 pixels back to the left in the time left.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let body = art.Rect2(0.0, 0.0, 4.0, 4.0);
    let velocity = art.Vec2(64.0, 8.0);
    let wall = art.Rect2(20.0, -4.0, 1.0, 32.0);
    let start = art.Motion2(body, velocity, art.Vec2(0.0, 0.0), 0, false, 0.0);
    let limit = art.rect_against(body, wall, art.Vec2(-1.0, 0.0));
    print(f"Rightmost x {limit.x:.0}");
    for bounce in [0.0, 0.5, 1.0] {
        let step = art.move_rect(start.body, start.velocity, 1.0, [wall], bounce)?;
        print(f"Position {step.body.x:.0} {step.body.y:.0}");
    }
    return ok(());
}
```

```text
Rightmost x 16
Position 16 8
Position -8 8
Position -32 8
```

### `lantern.rect_against`

Place a rectangle against a wall using a contact normal from `sweep_rect`.
A negative x puts the body against the left face, a positive x against the
right. A negative y puts it above the wall, a positive y below. Zero keeps
that coordinate. The placement accounts for rounding at fractional edges.

### `lantern.move_rect`

Move a body at a velocity in pixels per second. Use `event.dt` for the
time in a game. A bounce of zero slides along a wall. One reflects at
full speed. A value between them keeps that fraction of the perpendicular
speed. The parallel component stays unchanged. Start outside all walls.
Invalid rectangles, initial overlap, negative time, nonfinite values and
unrepresentable motion return errors.

### `lantern.Motion2`

Construct a [motion result](../api-types.md#lanternmotion2) or keep the
one returned by `move_rect`. The last contact normal is zero when there
was no collision. At rest, `grounded` reports support under the rectangle
at its final position. A move stops after eight impacts. If `remaining`
is positive, use it in a later step or discard it to cap catch-up work.

## Jump from a ledge

The character stands on the last pixel of a ledge. Move right and press
jump just after leaving it. Change `grace` to zero to try a stricter jump.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let walls = [art.Rect2(0.0, 40.0, 26.0, 2.0)];
    let body = art.Rect2(25.0, 30.0, 6.0, 10.0);
    let hero = art.platformer(body, walls)?;
    let usual = art.platform_defaults();
    let rules = art.PlatformSettings(50.0, usual.jump, usual.gravity, 300.0, 0.08, 0.12);
    let walking = art.step_platformer(hero, rules, 1.0, false, 0.05, walls)?;
    if !walking.grounded { print("Past the ledge"); }
    let airborne = art.Platformer(walking.body, walking.velocity, false,
                                  walking.grace, 0.0, false, false);
    let leaping = art.step_platformer(airborne, rules, 1.0, true, 0.02, walls)?;
    if leaping.jumped { print("Jumped!"); }
    return ok(());
}
```

```text
Past the ledge
Jumped!
```

### `lantern.platformer`

Place a stationary character and check for support beneath its feet.
Use a valid rectangle that starts outside the walls.

### `lantern.platform_defaults`

Start with a run speed of 112 pixels per second, a jump speed of 230,
gravity of 620 pixels per second squared and a fall limit of 460 pixels
per second. Allow a jump 80 ms after leaving a ledge or 100 ms before landing.

### `lantern.PlatformSettings`

Set [movement and timing](../api-types.md#lanternplatformsettings) in
pixels and seconds. Use zero to disable either jump allowance.

### `lantern.Platformer`

Restore a [character](../api-types.md#lanternplatformer) from its body,
velocity, floor contact, timers and edge flags. Start with `platformer`
when placing a new character.

### `lantern.step_platformer`

Pass a direction from −1 to 1, a jump **press**, elapsed seconds and
solid rectangles. Positive y points down. The direction is clamped and
each step uses up to eight sweeps to smooth motion. Use `jumped` and
`landed` to trigger sounds once. Both can be true on a buffered jump.
Negative or nonfinite settings and times, invalid moves and an exhausted
contact limit return errors.

## Switch scenes during a fade

Start on a title screen, then enter a garden halfway through a two-second
fade. The drawing code can pass the opacity to `lantern.fade` at the end of
each frame. Use `entered` to reset the player or play a sound once.

```rustv playground
use lantern as art;

fn main() {
    let title = art.scene("Title");
    let mut screen = art.change_scene(title, "Garden", 2.0);
    for i in 0..4 {
        screen = art.advance_scene(screen, 0.5);
        if screen.entered { print("Welcome!"); }
        let shade = art.transition_alpha(screen);
        print(f"{screen.name} at {screen.age:.1} s, shade {shade:.1}");
    }
    let restored = art.Scene("Garden", "Garden", 1.0, 0.0, 0.0, false);
    if screen == restored { print("Ready to play"); }
}
```

```text
Title at 0.5 s, shade 0.5
Welcome!
Garden at 0.0 s, shade 1.0
Garden at 0.5 s, shade 0.5
Garden at 1.0 s, shade 0.0
Ready to play
```

### `lantern.scene`

Create a scene at age zero. Its first `entered` flag is true.

### `lantern.change_scene`

Request a destination and the total transition time. The current scene
remains visible until the midpoint. Requests during a transition leave it
unchanged. Choosing the same name again restarts that scene. A nonpositive
or nonfinite duration switches immediately.

### `lantern.advance_scene`

Advance once per update with `event.dt`. Check `entered` on the returned
scene. One long frame can switch scenes and complete the transition.
The new age includes time after the switch. Zero, negative and nonfinite
steps clear the entry flag without changing the clock.

### `lantern.transition_alpha`

Get a smooth opacity from 0 to 1 and back. The result is zero outside a
transition. Draw the scene first and fade over it last.

### `lantern.Scene`

Reconstruct a [scene clock](../api-types.md#lanternscene) from its six
fields. For a settled scene set both names to the active name, set the
duration and elapsed time to zero, and choose whether to run entry logic.

## Pause a sliding scene

Pause for five seconds during a one-second transition. The outgoing
scene keeps its place. Draw at the returned horizontal offset to slide
the next scene in from the right.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let game = art.scene_stack("Hill");
    let slide = art.change_scene(game.current, "Lake", 1.0);
    let start = art.SceneStack(slide, game.paused);
    let play = art.advance_stack(start, 0.25);
    let menu = art.push_scene(play, "Pause");
    let back = art.pop_scene(art.advance_stack(menu, 5.0))?;
    for s in [back.current, art.advance_stack(back, 0.5).current] {
        let x = art.slide_offset(s, 160.0);
        print(f"{s.name} at {x:.0}");
    }
    return ok(());
}
```

```text
Hill at -80
Lake at 80
```

### `lantern.scene_stack`

Start a named scene with no suspended scenes.

### `lantern.SceneStack`

Pair the active clock with a [list of paused clocks](../api-types.md#lanternscenestack).
Keep gameplay data alongside the stack.

### `lantern.push_scene`

Suspend the running clock and start another. Pause and help screens can nest.

### `lantern.pop_scene`

Resume the last paused clock with `entered` cleared. Popping the root returns an error.

### `lantern.advance_stack`

Advance the active clock by seconds. Paused clocks keep their ages and transition progress.

### `lantern.slide_offset`

Slide left by a distance over the outgoing half and return from the right
over the incoming half. A negative distance reverses the direction.

## Pick and paint a tile

Imagine a pointer at (30, 21). Fill its cell and print the position of
the cell's center. Change the pointer to (56, 21) to test the right edge.
To try this with a real pointer, [map a garden in Honey Trail](../lantern-sketch.md#map-a-garden).

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let page = art.frame(64, 40)?;
    art.clear(page, 0x172538);
    let board = art.TileGrid(art.Vec2(8.0, 4.0), 3, 2, 16, 16);
    let dot = art.sprite(art.pixel_art([".0.", "000", ".0."], [0xffcd72])?);
    let mut map = [0; 6];
    if let some(cell) = art.tile_at(board, art.Vec2(30.0, 21.0)) {
        let index = option_ok_or(art.tile_index(board, cell), "outside")?;
        map[index] = 1;
        let at = option_ok_or(art.tile_cell(board, index), "bad index")?;
        let p = art.tile_origin(board, at);
        let c = art.tile_center(board, at);
        print(f"Tile {index} starts at {p.x}, {p.y}");
        print(f"Center {c.x}, {c.y}");
    }
    return art.draw_tiles(page, board, [dot], map);
}
```

```text
Tile 4 starts at 24.0, 20.0
Center 32.0, 28.0
```

### `lantern.TileGrid`

Set the top-left origin, column count, row count, tile width and tile
height. The origin rounds to the nearest pixel, with halves away from
zero. Picking and drawing use that same pixel.

### `lantern.tile_at`

Find the cell under a screen position. In a game pass `art.pointer(event)`.
Left and top edges belong to the cell, right and bottom edges to the next
cell. Positions outside the board, nonfinite coordinates, and zero-sized
tiles return `none()`.

### `lantern.tile_index`

Convert a cell into a zero-based list index in row order. Return `none()`
for an out-of-bounds cell or integer overflow.

### `lantern.tile_cell`

Convert a zero-based list index back into a column and row, or return
`none()` when there is no such cell.

### `lantern.tile_origin`

Find the upper-left corner of a tile. This projects even cells beyond the
board, which is useful for placing an actor just off the edge.

### `lantern.tile_center`

Find the middle of the cell. Use the result to draw a marker or convert
a [route](#route-around-a-blocked-cell) into a line on the screen.

### `lantern.draw_tiles`

Paint one row at a time from a flat list of IDs. Zero leaves the
background untouched. One draws the first sprite, two draws the second,
and so on. Each sprite scales to the dimensions of a single tile. The
board must be nonempty and have exactly one ID per cell. Invalid IDs or
dimensions return an error before painting. The same limits as
`lantern.blit` apply to tile positions and sizes.

## Turn tiles into platforms

Tile IDs 1 and 2 are solid. Changing the list to `[2]` makes the first
platform disappear. Use the same layout to draw the tiles and move a
[platform character](#jump-from-a-ledge).

```rustv playground
use lantern as art;
use std grid;

fn main() -> result<unit> {
    let level = grid.from_rows([[1, 1, 0, 0], [0, 1, 2, 1]])?;
    let layout = art.tiles_for(level, art.Vec2(8.0, 32.0), 16, 16)?;
    for wall in art.tile_walls(layout, level, [1, 2])? {
        print(f"At {wall.x:.0} {wall.y:.0}, width {wall.width:.0}");
    }
    return ok(());
}
```

```text
At 8 32, width 32
At 24 48, width 48
```

### `lantern.tile_walls`

Group each horizontal run of solid tiles into a single wall. Adjacent
IDs may differ. The result follows row order. Rebuild the walls after
edits. Invalid layouts, mismatched dimensions and solid ID zero return errors.

## Paint a tile map

Find the hidden chest in **Pocket Cove**. Hold down the pointer and
drag across the islands to dig. The sand and the treasure share one
picture until you find tile 4. Move the 4 to a different square to
play again, or add a second one to reveal two chests at once.

```rustv playground
use lantern as art;

fn main() -> result<unit> {
    let wave = art.sprite(art.pixel_art([
        "........", "........", "....0...", ".011.10.",
        "........", "........", "........", "........",
    ], [0x49babc, 0x86ede0])?);
    let sand = art.sprite(art.pixel_art([
        "00000000", "00200000", "00000000", "00000100",
        "00000000", "01000000", "00000020", "00000000",
    ], [0xffdb89, 0xe6ab67, 0xffefb4])?);
    let palm = art.sprite(art.pixel_art([
        "00000220", "02222332", "23332300", "30031330",
        "00001300", "00001000", "00011000", "00000000",
    ], [0xffdb89, 0x9b5148, 0x6eca68, 0x147761])?);
    let chest = art.sprite(art.pixel_art([
        "00000000", "00111100", "01322310", "01111110",
        "01233210", "01322310", "01111110", "00000000",
    ], [0xffdb89, 0x653756, 0xcb5644, 0xffb944])?);
    let cove = art.tile_map(art.Vec2(0.0, 0.0), 16, 16, [wave, sand, palm, chest], [
        [0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0],
        [0, 0, 3, 2, 0, 0, 0, 1, 0, 0, 0, 0],
        [1, 2, 2, 2, 3, 0, 0, 0, 3, 2, 0, 1],
        [0, 0, 2, 3, 0, 1, 0, 2, 2, 4, 2, 0],
        [0, 1, 0, 0, 0, 0, 0, 0, 2, 2, 0, 0],
        [0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0, 1],
    ])?;
    // Until the treasure is found, draw sand in its place.
    let chart = art.TileMap(cove.layout, cove.board, [wave, sand, palm, sand]);
    art.sketch("Pocket Cove", 192, 112, |page, e| {
        art.backdrop(page, 0x238da8, 0x13416b)?;
        art.draw_map(page, chart)?;
        if e.left {
            if let some(hit) = art.pick_map(chart, art.pointer(e)) {
                let names = ["Sea", "Wave", "Sand", "Palm", "Treasure!"];
                if hit.value == 4 { art.draw_map(page, cove)?; }
                art.outline(page, hit.origin.x, hit.origin.y, 16, 16, 0xfff3b0)?;
                let label = names[hit.value];
                return art.caption(page, 100.0, 1, f"{label} at {hit.x}, {hit.y}", 0xfff3b0);
            }
        }
        art.caption(page, 100.0, 1, "Touch the sand to dig", 0xc4fff0)
    })
}
```

### `lantern.tile_map`

Turn rows of tile IDs into a [map](../api-types.md#lanterntilemap).
Give the top left corner, the pixel size of one tile and the sprites
in ID order. Zero leaves the background visible. One draws the first
sprite. Each row must have the same positive length. The constructor
checks every ID and applies the [layout limits](#pick-and-paint-a-tile).

### `lantern.TileMap`

Reuse an existing layout and board with another set of sprites.
Pocket Cove uses sand for both IDs 2 and 4 on its treasure chart.
You can also pass the board to [grid](grid.md) for edits and paths.

### `lantern.draw_map`

Draw a map at its origin. The layout must match the board. All IDs
and dimensions are checked before any tile is painted, including on
a map assembled with `TileMap`. Draw more maps in sequence to layer
trees, fences or other scenery over the ground.

### `lantern.pick_map`

Look up a tile at a pixel position. An empty cell returns a tile with
value zero. Outside the map, on an invalid layout or for a missing
sprite at that position, the result is `none()`. The returned tile
also gives the column, row, index, origin and center.

## Draw and pick a grid of values

Paint a row of fruit and a row of leaves. A tap at (33, 17) adds a
white dot to the middle fruit. Move the point down by 24 pixels to
mark a leaf instead. For a live version, try the [tile painter](../lantern-sketch.md#paint-connected-tiles).

```rustv playground
use lantern as art;
use std grid;

fn paint(art.Frame page, art.Tile<text> tile) -> result<unit> {
    if tile.value == "marker" {
        return art.circle(page, tile.center.x, tile.center.y, 3.0, 0xffffff);
    }
    let ink = if tile.value == "berry" { 0xff7182 } else { 0x53dca3 };
    art.circle(page, tile.center.x, tile.center.y, 9.0, ink)
}

fn main() -> result<unit> {
    let page = art.frame(88, 64)?;
    art.clear(page, 0x182043);
    let garden = grid.from_rows([["berry", "berry", "berry"], ["leaf", "leaf", "leaf"]])?;
    let tiles = art.tiles_for(garden, art.Vec2(8.0, 8.0), 24, 24)?;
    let bounds = art.tile_bounds(tiles)?;
    print(f"Garden {bounds.width} by {bounds.height}");
    art.draw_grid(page, tiles, garden, paint)?;
    if let some(first) = art.grid_tile(tiles, garden, 0) {
        print(f"First tile at {first.origin.x}, {first.origin.y}");
    }
    if let some(hit) = art.pick_tile(tiles, garden, art.Vec2(33.0, 17.0)) {
        print(f"{hit.value} at {hit.x},{hit.y}");
        paint(page, art.Tile::{value: "marker", ..hit})?;
    }
    ok(())
}
```

```text
Garden 72.0 by 48.0
First tile at 8.0, 8.0
berry at 1,0
```

### `lantern.tiles_for`

Build a layout with the same number of rows and columns as a [grid](grid.md).
Pass the upper-left corner and the size of one tile in pixels. Reuse it
when values change. Rebuild it when the number of rows or columns changes.
Invalid grids and layouts return an error.

### `lantern.tile_bounds`

Return the rectangle covered by all the tiles, starting at the rounded
origin. The layout needs positive rows and columns, tile sides of 1 to
8192 pixels, at most 16777216 pixels per tile and finite tile origins
in the range −16384 through 16384. The rectangle can extend off screen.

### `lantern.Tile`

A value together with its zero-based list index, column `x`, row `y`,
upper-left corner and center. The last two positions use screen pixels.
The [original grid](grid.md) keeps its value when you edit a copy.

### `lantern.grid_tile`

Look up a tile by its row-order index. Return `none()` if the index is
out of range, the grid is invalid, the layout has a different shape or
the tile has zero size or a nonfinite center.

### `lantern.pick_tile`

Find a tile by screen position. Try `art.pick_tile(tiles, garden, art.pointer(e))`
in a game. Return `none()` outside the board. The same shape checks as
`lantern.grid_tile` apply.

### `lantern.draw_grid`

Call a drawing function once for each tile in row order. The function
receives the frame and a tile with the matching value type. Invalid
layouts or mismatched grids fail before the first call. If the callback
returns an error, drawing stops there and earlier pixels remain.

## Recolor a butterfly

Draw one sprite from a grid of palette indices. Make a second version by
choosing the RGBA value of each pixel. Try a new color for the spots, or
turn a wing into a different shape by changing the numbers in one row.

```rustv playground
use lantern as art;
use std grid;

fn main() -> result<unit> {
    let wings = grid.from_rows([
        [1, 1, 0, 0, 0, 1, 1],
        [1, 2, 1, 3, 1, 2, 1],
        [0, 1, 1, 3, 1, 1, 0],
        [0, 2, 1, 3, 1, 2, 0],
        [0, 1, 0, 0, 0, 1, 0]
    ])?;
    let day = [0, 0xff8569ff, 0xffe489ff, 0x795289ff];
    let dusk = [0, 0x8291ffff, 0x6bfadaff, 0xffe489ff];
    let warm = art.palette_sprite(wings, day)?;
    let night = grid.map_indexed(wings, |_, _, i| dusk[i])?;
    let cool = art.grid_sprite(night)?;

    let page = art.frame(176, 80)?;
    art.clear(page, 0x191939);
    art.stamp(page, warm, 12.0, 15.0, 10)?;
    art.stamp(page, cool, 94.0, 15.0, 10)?;
    print(f"{wings.width} by {wings.height} pixels");
    ok(())
}
```

```text
7 by 5 pixels
```

### `lantern.palette_sprite`

Make a sprite with one pixel per cell. Each integer in the [grid](grid.md)
is a zero-based index into a list of 1 to 256 colors in `0xRRGGBBAA`
form. Every index needs a color. Here the first color is zero, so those
pixels leave the background visible. Use `0x000000ff` for opaque black.

### `lantern.grid_sprite`

Make a sprite from a [grid](grid.md) of `0xRRGGBBAA` pixels. Both sprite
helpers return an error for an invalid grid or color. The sprite keeps
its pixels when the board changes. Build it once and reuse it with
`art.stamp` or `art.blit` until the next edit. Use
[`art.draw_grid`](#draw-and-pick-a-grid-of-values) when each cell needs its
own drawing code.

## Make a pair of wings

Paint one wing in **Sprites**. The program mirrors your edit to make
the other wing. Try changing the peach spots to sky blue.

```rustv playground
use lantern as art;
use std grid;

fn main() -> result<unit> {
    let wing = art.pixel_art([
        "001....",
        "02211..",
        "012221.",
        ".011121",
        "..03331",
        ".032331",
        ".03331.",
        "..011.."
    ], [0x66407f, 0xf68078, 0xffcb92, 0xb890ef])?;
    let pixels = art.pixel_grid(wing)?;
    let other = art.grid_image(grid.flipped(pixels, true, false)?)?;
    let page = art.frame(160, 100)?;
    art.clear(page, 0x182146);
    art.stamp(page, art.sprite(wing), 20.0, 18.0, 8)?;
    art.stamp(page, art.sprite(other), 84.0, 18.0, 8)?;
    art.rounded_rect(page, 76.0, 38.0, 8, 32, 4, 0xffde94)?;
    art.line(page, 79.0, 40.0, 71.0, 25.0, 0xffde94)?;
    art.line(page, 80.0, 40.0, 88.0, 25.0, 0xffde94)?;
    ok(())
}
```

### `lantern.pixel_grid`

Read an image into a [grid](grid.md) with one `0xRRGGBBAA` integer per
pixel. This copies the colors, including RGB values under transparent
pixels. Edit the grid independently of the original image. For larger
pictures, create the grid before entering the frame loop. Try this in
[Koi Prints](../lantern-sketch.md#stamp-a-koi-pond), where one drawing
supplies two stamps.

### `lantern.grid_image`

Turn a grid of RGBA colors into an image. Dimensions must be positive
and match the number of cells. Each color needs to fit in 32 bits.
If you want a sprite, [`lantern.grid_sprite`](#recolor-a-butterfly)
combines this step with `lantern.sprite`.

## Trace a walk on a board

Put up two hedges, then draw a dotted trail from the left edge to the
right. Replace the top `"#"` with `"."` to open a shortcut. [Honey Trail](../index.html#play/honey)
uses the same points to move a bee between flowers.

```rustv playground
use lantern as art;
use std grid;

fn main() -> result<unit> {
    let park = grid.from_rows([
        [".", "#", ".", ".", "."],
        [".", "#", ".", "#", "."],
        [".", ".", ".", "#", "."],
    ])?;
    let layout = art.tiles_for(park, art.Vec2(8.0, 8.0), 24, 24)?;
    let gate = art.GridPoint(4, 0);
    let some(routes) = art.routes_for(park, gate, |kind| kind == "#") else {
        return err("Blocked gate");
    };
    let some(path) = art.tile_path(layout, routes, art.GridPoint(0, 0)) else {
        return err("No way through");
    };
    let page = art.frame(136, 88)?;
    art.clear(page, 0x15263e);
    art.draw_grid(page, layout, park, |p, tile| {
        let ink = if tile.value == "#" { 0x43a47c } else { 0x254959 };
        art.rounded_rect(p, tile.origin.x, tile.origin.y, 22, 22, 4, ink)
    })?;
    if list_len(path) > 1 { art.stroke(page, path, false, 0xffc55d)?; }
    for point in path { art.circle(page, point.x, point.y, 3.0, 0xffea80)?; }
    ok(())
}
```

### `lantern.routes_for`

Pass the same [grid](grid.md#find-a-path-around-walls) you draw, a
`GridPoint` goal and a test that returns `true` for a wall. The search
checks the board and goal coordinates, then tests each cell once in row
order. An invalid grid, out-of-bounds goal or blocked goal gives `none()`.
Reuse the result for every character going to that goal.

### `lantern.tile_path`

Return a list of tile centers from the start to the goal, including
both endpoints. The layout must be valid and match the route dimensions.
A mismatch, invalid layout or missing path gives `none()`. At the goal
you get a single point. With at least two points you can draw a stroke
or [follow a route](#move-along-a-route).

## Route around a blocked cell

Put the start and goal at opposite ends of a three-cell row. A wall between them forces a detour through the open row below. Compute the distances once and reuse them for every actor moving towards the same goal. Rebuild the routes when a wall or the goal moves.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let start = lantern.GridPoint(0, 0);
    let goal = lantern.GridPoint(2, 0);
    let blocked = [false, true, false, false, false, false];
    let some(routes) = lantern.routes_to(3, blocked, goal) else {
        return err("Invalid map or blocked goal");
    };
    if let some(steps) = lantern.grid_distance(routes, start) {
        print(int_text(steps));
    }
    if let some(next) = lantern.grid_next_step(routes, start) {
        print(text_join([int_text(next.x), int_text(next.y)], ","));
    }
    if let some(path) = lantern.grid_path(routes, start) {
        print(int_text(list_len(path)));
    }
    return ok(());
}
```

```text
4
0,1
5
```

### `lantern.GridPoint`

Create a zero-based column and row. In this map, moving east increases `x` and moving south increases `y`. Track visited cells in a `set<lantern.GridPoint>`. Points sort by `x`, then `y`.

### `lantern.routes_to`

Search outwards from the goal in four directions, one step per cell. Supply the row width and a row-major list with `true` for each wall. Zero width, incomplete rows, an out-of-bounds goal or a blocked goal gives `none()`. A valid map can still contain unreachable cells.

### `lantern.grid_distance`

Return the minimum number of moves to the goal. The example prints `4`. A blocked, unreachable or out-of-bounds start gives `none()`. The goal itself has distance zero.

### `lantern.grid_next_step`

Choose the neighbor with the lowest distance, breaking ties in east, west, south, north order. The first move here is `0,1`. A blocked start can step onto a reachable neighbor. At the goal the answer is the goal itself. Invalid starts and cells without a route give `none()`.

### `lantern.grid_path`

Collect the start, each step and the goal. Four moves give five points here. A start at the goal gives a one-point path. If a step cannot reach the goal, the call returns `none()`.

## Check grid indices and neighbors

For a two-by-two open map with the goal at the top right, the bottom-left cell has index `2`. Its eastern neighbor has index `3`. Try side `1` for west and the second print disappears because there is no cell to the left.

```rustv playground
use lantern;

fn main() {
    let goal = lantern.GridPoint(1, 0);
    let routes = lantern.GridRoutes(2, 2, goal, [1, 0, 2, 1]);
    let cell = lantern.GridPoint(0, 1);
    if let some(index) = lantern.grid_index(routes, cell) {
        print(int_text(index));
        let count = list_len(routes.distances);
        if let some(east) = lantern.grid_neighbor(index, routes.width, count, 0) {
            print(int_text(east));
        }
    }
}
```

```text
2
3
```

### `lantern.GridRoutes`

Construct a map from a width, height, goal and one distance per cell. The constructor accepts the supplied distances as they stand. Prefer `lantern.routes_to` to calculate them and mark walls and unreachable cells.

### `lantern.grid_index`

Convert a point to `y * width + x`. An out-of-bounds point or a distance list inconsistent with the dimensions gives `none()`. A wall still has an index.

### `lantern.grid_neighbor`

Find an adjacent index on a rectangular grid with the given total cell count. Sides `0`, `1`, `2` and `3` mean east, west, south and north. Zero width, an incomplete row, an invalid side or index, or a move across an edge gives `none()`. This checks geometry only, so a neighbor can be a wall.

## Measure alignment

Compute the same dot product from vectors and from raw components. These perpendicular directions both give zero.

```rustv playground
use lantern;

fn main() {
    let a = lantern.Vec2(2.0, 1.0);
    let b = lantern.Vec2(-1.0, 2.0);
    print(f32_text(lantern.dot(a, b)));
    print(f32_text(lantern.vec2_dot(a.x, a.y, b.x, b.y)));
}
```

```text
0.0
0.0
```

### `lantern.dot`

Multiply corresponding components of two vectors and sum them. For unit directions this equals the cosine of the angle between them.

### `lantern.vec2_dot`

Compute the two-dimensional dot product directly from `ax`, `ay`, `bx` and `by` without constructing records.

## Follow a three-dimensional segment

Construct two endpoints four units apart. Visit the midpoint using both a direction and interpolation. The two computed points have a distance of zero.

```rustv playground
use lantern;

fn main() {
    let a = lantern.Vec3(1.0, 2.0, 3.0);
    let b = lantern.Vec3(1.0, 2.0, 7.0);
    let delta = lantern.sub3(b, a);
    let unit = lantern.normalize3(delta);
    let middle = lantern.add3(a, lantern.scale3(unit, 2.0));
    print(f32_text(lantern.length3(delta)));
    print(f32_text(lantern.distance3(middle, lantern.lerp3(a, b, 0.5))));
}
```

```text
4.0
0.0
```

### `lantern.Vec3`

Construct a three-component point or vector with `f32` fields `x`, `y` and `z`.

### `lantern.sub3`

Subtract corresponding components in three dimensions. The difference of two positions is a displacement.

### `lantern.normalize3`

Return the unit direction of a 3D vector, or zero when its length is at most 0.000001.

### `lantern.scale3`

Multiply all three components by a scalar to change length or reverse orientation.

### `lantern.add3`

Sum corresponding coordinates to translate a point or combine three-dimensional vectors.

### `lantern.length3`

Compute a vector’s three-dimensional Euclidean length.

### `lantern.distance3`

Measure the Euclidean distance between two three-dimensional positions.

### `lantern.lerp3`

Travel a fraction of the way from the first 3D point to the second. The fraction is unconstrained, allowing extrapolation beyond the segment.

## Cross midnight and sample dawn

A day lasts 24 real seconds in this simulation. Starting at 23:00 and taking a seven-second step reaches the center of dawn on day one. Light and darkness each contribute half of the total.

```rustv playground
use lantern;

fn main() {
    let settings = lantern.WorldClockConfig(24.0, 23.0, 6.0, 18.0, 2.0);
    let start = lantern.world_clock(settings);
    let later = lantern.clock_advance(start, 7.0);
    let day = lantern.day_cycle(later);
    let dawn = lantern.DayCycleSample(1, 6.0, 0.25, lantern.DayPhase::Dawn, 0.5, 0.5, 1.0);
    if day == dawn {
        print(f"dawn on day {day.day_index}");
        print(f32_text(day.daylight));
    }
}
```

```text
dawn on day 1
0.5
```

### `lantern.WorldClockConfig`

Choose real seconds per day, starting hour, sunrise, sunset and total twilight duration. Hours use a 24-hour cycle. Sunset may come before sunrise on the dial, placing daylight across midnight.

### `lantern.world_clock`

Start at day zero. Invalid settings fall back to defaults. The starting hour wraps, and twilight shortens when necessary to keep dawn and dusk from overlapping.

### `lantern.clock_advance`

Return the next clock after a real-time step in seconds. Zero, negative and non-finite deltas leave it unchanged. The calendar stops counting at the greatest `int`, while the hour keeps advancing.

### `lantern.day_cycle`

Sample the current phase and lighting without advancing time. When twilight is zero, day begins at sunrise and night begins at sunset. Otherwise the daylight transition follows a smooth cubic curve.

### `lantern.DayCycleSample`

Construct a known sample from the day number, hour, fraction of the day, phase, daylight, night and twilight. Use this to check a schedule or provide a fixed lighting preset.

## Save a calendar position

Save the integer day and double-precision hour separately to retain small time steps on very large calendars. A fractional day is convenient for shorter schedules. Setting a new hour wraps within the chosen day.

```rustv playground
use lantern;

fn main() {
    let schedule = lantern.clock_defaults();
    let saved = lantern.WorldClock(schedule, 12, 18.0f64);
    let elapsed = lantern.clock_elapsed(saved);
    let restored = lantern.clock_restore(lantern.world_clock(schedule), elapsed);
    if restored == saved { print("restored"); }
    let late = lantern.clock_position(restored, 12, -1.0f64);
    let sample = lantern.day_cycle(late);
    if sample.hour == lantern.clock_hour(-1.0) {
        print(f32_text(sample.hour));
    }
}
```

```text
restored
23.0
```

### `lantern.clock_defaults`

Return a 1,440-second day starting at 08:00, with sunrise at 06:00, sunset at 18:00 and 1.5 hours of twilight at each transition.

### `lantern.WorldClock`

Rebuild a saved clock with normalized settings, a calendar day and an hour in the half-open range from zero to 24. To handle an arbitrary hour, use `lantern.clock_position`.

### `lantern.clock_position`

Replace both the day and double-precision hour. A negative hour wraps back from midnight. A non-finite hour leaves the clock unchanged.

### `lantern.clock_hour`

Wrap a single-precision hour into one day. This returns zero for non-finite input. Times just before midnight stay below 24 even when the remainder rounds up.

### `lantern.clock_elapsed`

Convert the calendar and hour into one double-precision day count. The fraction loses precision over long timelines.

### `lantern.clock_restore`

Set the day and hour from a finite nonnegative day count. Other inputs preserve the existing clock.

## Place an object on a terrain triangle

A quad has four heights in row-major order. Imagine the corner nearest the minimum x and z is A. Moving along x reaches B. Moving along z from A reaches C. The last corner is D. The mesh joins B and C, so a hill can be higher at the center than the average of all four corners.

```rustv playground
use lantern;

fn main() {
    let cell = lantern.TerrainCell(lantern.Vec2(0.0, 0.0), lantern.Vec2(1.0, 1.0),
                                   0.0, 2.0, 2.0, 0.0);
    if !lantern.terrain_valid(cell) { return; }
    let u = lantern.terrain_coordinate(cell.min.x, cell.max.x, 0.5f64);
    if lantern.terrain_height(cell, u, u) == 2.0f64 { print("ridge"); }
    let some(top) = lantern.terrain_surface(cell, 0.5f64, 0.5f64) else { return; };
    let normal = lantern.slope_normal(2.0f64, 2.0f64);
    let expected = lantern.TerrainSurface(lantern.Vec3(0.5, 2.0, 0.5), normal, 0);
    if top == expected { print(f32_text(top.point.y)); }
}
```

```text
ridge
2.0
```

### `lantern.TerrainCell`

Specify opposite corners of a rectangle in the x/z plane. The second component of each 2D point is z. Give four world heights in the order A, B, C, D.

### `lantern.terrain_valid`

Check that both axes have positive extent and all coordinates and heights are finite.

### `lantern.terrain_coordinate`

Map one world coordinate into the closed unit interval between two increasing grid edges. Coordinates outside the cell clamp to the nearest edge.

### `lantern.terrain_height`

Interpolate height within the triangle containing the normalized x and z coordinates. Pass values from zero to one. The first triangle includes the shared diagonal.

### `lantern.slope_normal`

Get the upward unit normal from the changes in height per world unit along x and z. For a level plane the normal points straight up.

### `lantern.terrain_surface`

Project a world x/z position onto the cell, clamping to its edges. Returns `none` for an invalid cell or a non-finite position.

### `lantern.TerrainSurface`

Pair a point and its geometric normal with the face number. Face zero touches A and face one touches D.

## Pick the near side of a ridge

The ray below begins two units to the left. It enters the cell above the terrain, crosses both sides of the ridge and leaves above the terrain. The first contact is a quarter of a unit inside the cell.

```rustv playground
use lantern;

fn main() {
    let cell = lantern.TerrainCell(lantern.Vec2(0.0, 0.0), lantern.Vec2(1.0, 1.0),
                                   0.0, 2.0, 2.0, 0.0);
    let eye = lantern.Vec3(-2.0, 1.5, 0.5);
    let east = lantern.Vec3(1.0, 0.0, 0.0);
    let span = lantern.RayInterval(0.0f64, 8.0f64);
    let some(inside) = lantern.clip_ray_axis(span, 0.0, 1.0, eye.x, east.x) else { return; };
    let first = lantern.RayInterval(inside.enter, 2.5f64);
    if lantern.ray_crossing(first, 0.5f64, -0.5f64) == some(2.25f64) { print("crossing"); }
    let some(hit) = lantern.ray_terrain(cell, eye, east, span) else { return; };
    let some(face) = lantern.terrain_surface(cell, 0.25f64, 0.5f64) else { return; };
    if hit == lantern.TerrainRayHit(2.25, face) { print(f32_text(hit.distance)); }
}
```

```text
crossing
2.25
```

### `lantern.RayInterval`

Specify an inclusive range of ray parameters. A unit direction makes these distances in world units.

### `lantern.clip_ray_axis`

Limit a ray interval to the portion between two parallel planes. Pass the bounds, origin and direction along their shared axis. A parallel ray stays in the interval if its origin is within bounds. A miss returns `none`.

### `lantern.ray_crossing`

Find the first zero of a linear function given its values at the ends of a finite interval. A segment that starts at zero returns the start of the interval. If neither end is zero and both have the same sign, there is no crossing.

### `lantern.ray_terrain`

Intersect a nonzero ray with both triangles. Returns the closest contact from either side within a nonnegative interval. An infinite upper bound permits any parameter representable by a finite `f32`. A miss or invalid input returns `none`.

### `lantern.TerrainRayHit`

Keep the parameter of the first intersection and its surface details together. The point and normal come from the mesh.

## Test a point against a box

An axis-aligned bounding box, or AABB, has a minimum and maximum corner. The two unit boxes below meet at the plane where x is one. The point in the middle of that face belongs to both boxes.

```rustv playground
use lantern;

fn main() {
    let origin = lantern.Vec3(0.0, 0.0, 0.0);
    let left = lantern.Aabb(origin, lantern.Vec3(1.0, 1.0, 1.0));
    let right = lantern.Aabb(lantern.Vec3(1.0, 0.0, 0.0), lantern.Vec3(2.0, 1.0, 1.0));
    let point = lantern.Vec3(1.0, 0.5, 0.5);
    if lantern.finite3(point) && lantern.aabb_valid(left) {
        if lantern.aabb_contains(left, point) && lantern.aabb_contains(right, point) {
            print("shared face");
        }
    }
    if lantern.aabb_intersects(left, right) { print("touching"); }
}
```

```text
shared face
touching
```

### `lantern.Aabb`

Construct a box from its lower and upper corners. The constructor keeps both vectors as supplied. Use `lantern.aabb_valid` before relying on corners from external data.

### `lantern.finite3`

Check that all three components are finite. A NaN or infinity in any component gives `false`.

### `lantern.aabb_valid`

Check that both corners are finite and every minimum component is at most the corresponding maximum. A flat box with equal endpoints on an axis is valid.

### `lantern.aabb_contains`

Test a point against all three closed intervals. Faces, edges and corners count as inside. An invalid box gives `false`.

### `lantern.aabb_intersects`

Return `true` when two valid boxes share at least one point. Two boxes touching at a corner intersect. Use `lantern.sweep_aabb` to test motion during a step.

## Stop a moving box at a wall

A point starts at x = 0. A unit box starts with its right face at x = 1. With a wall at x = 3, the point travels three units before contact. The box can travel only two units of an eight-unit step. Its contact fraction is 0.25 and the wall faces left.

```rustv playground
use lantern;

fn main() {
    let zero = lantern.Vec3(0.0, 0.0, 0.0);
    let body = lantern.Aabb(zero, lantern.Vec3(1.0, 1.0, 1.0));
    let wall = lantern.Aabb(lantern.Vec3(3.0, 0.0, 0.0), lantern.Vec3(4.0, 2.0, 2.0));
    let right = lantern.along_axis3(0, 1.0);
    if let some(distance) = lantern.ray_aabb(wall, zero, right, 8.0) {
        print(f32_text(distance));
    }
    let step = lantern.along_axis3(0, 8.0);
    if let some(hit) = lantern.sweep_aabb(body, step, wall) {
        let expected = lantern.SweepHit(0.25, lantern.along_axis3(0, -1.0));
        if hit == expected { print("left face"); }
        print(f32_text(lantern.axis3(step, 0) * hit.fraction));
    }
}
```

```text
3.0
left face
2.0
```

### `lantern.axis3`

Read one vector component. Axis zero selects x, one selects y and other values select z. Use indices zero through two when looping over the axes.

### `lantern.along_axis3`

Set one component to the supplied amount and the other two to zero. Axes follow `lantern.axis3`. A negative amount reverses the direction.

### `lantern.ray_aabb`

Find the first parameter `t` from zero through `limit` where `origin + direction * t` lies in the closed box. A unit direction makes `t` a distance. A start inside gives zero. A miss, invalid box, nonfinite vector, negative limit or NaN limit gives `none()`.

### `lantern.SweepHit`

Pair a fraction of a motion step with a contact normal. Construct a known hit to check a calculation, as in this example. The constructor stores the supplied values without normalizing them.

### `lantern.sweep_aabb`

Test the moving box across the entire displacement, including the endpoint. A blocking contact returns a fraction between zero and one and an outward normal. Corner ties prefer x, then y, then z. Initial overlap gives zero with a zero normal. Sliding along a touching face or moving away is allowed. A clear path or invalid input gives `none()`.

## Slide a box along a shelf

The shelf begins two units from the right side of the moving box. Ask to move eight units along x and one along y. The x motion stops at the shelf but the y motion continues. Translate both corners by the allowed displacement. The right side finishes at x = 3.

```rustv playground
use lantern;

fn main() {
    let zero = lantern.Vec3(0.0, 0.0, 0.0);
    let body = lantern.Aabb(zero, lantern.Vec3(1.0, 1.0, 1.0));
    let shelf = lantern.Aabb(lantern.Vec3(3.0, 0.0, 0.0), lantern.Vec3(5.0, 3.0, 1.0));
    let request = lantern.Vec3(8.0, 1.0, 0.0);
    let limit = lantern.aabb_axis_limit(body, shelf, 0, request.x, request.x, true);
    let shift = lantern.clip_aabb(body, request, [shelf]);
    let end = lantern.translate_aabb(body, shift);
    print(f32_text(limit));
    print(f32_text(shift.y));
    print(f32_text(end.max.x));
}
```

```text
2.0
1.0
3.0
```

### `lantern.aabb_axis_limit`

Limit motion along a single axis against one obstacle. Start `amount` at the requested displacement and carry the result forward for each wall. With `clip` enabled, keep up to the gap at contact. With it disabled, a blocking hit cancels the move. A move out of an existing overlap can proceed if it clears the wall completely.

### `lantern.clip_aabb`

Return the allowed displacement after checking x, then y, then z against the list of walls. This order lets motion continue along a surface. Use `lantern.sweep_aabb` to test a straight diagonal segment. Invalid starting bounds, displacement or destination bounds produce a zero vector.

### `lantern.translate_aabb`

Add the same vector to both corners and return the translated box. This preserves its dimensions and leaves the original unchanged.

## Walk off a ledge

A walker starts at rest. A stick held halfway forward requests a speed of two units per second. Ground acceleration limits the first step to one unit per second. After the walker crosses the edge, the new floor is two units lower. A jump on the next tick has no effect while the walker is in the air.

```rustv playground
use lantern;

fn main() {
    let forward = lantern.walk_heading(lantern.Vec3(0.0, 0.5, -1.0));
    let right = lantern.Vec3(1.0, 0.0, 0.0);
    let stick = lantern.Vec2(0.0, 0.5);
    let settings = lantern.WalkSettings(4.0, 10.0, 2.0, 5.0, 10.0);
    let start = lantern.WalkMotion(lantern.Vec3(0.0, 0.0, 0.0), true);
    let first = lantern.walk_velocity(start, settings, stick, forward, right, false, 0.1);
    let falling = lantern.walk_support(first, first.y * 0.1, -2.0);
    let next = lantern.walk_velocity(falling, settings, stick, forward, right, true, 0.1);
    let eye = lantern.walk_approach(1.5, 1.0, 0.25);
    print(f32_text(first.z));
    print(f32_text(next.y));
    print(f32_text(eye));
}
```

```text
-1.0
-2.0
1.25
```

### `lantern.WalkMotion`

Store velocity in world units per second and whether the character has floor support. Positive y points up. Use the result of `walk_support` as the next tick's starting motion.

### `lantern.WalkSettings`

Supply horizontal speed, acceleration on the ground, acceleration in the air, jump speed and gravity in that order. Positive gravity pulls the character down. Choose a different speed for sprinting or crouching.

### `lantern.walk_heading`

Remove the vertical component of a camera axis and normalize its horizontal direction. A nearly vertical axis keeps its small horizontal components.

### `lantern.walk_velocity`

Compute one tick of first-person movement. Stick x strafes and y moves forward. Diagonal input is limited to unit length. Pass a jump press for a single tick. Time in seconds is clamped to the range from zero to 0.1. A non-finite time preserves the old velocity. Multiply by the same clamped time for displacement, then resolve collisions in the game world.

### `lantern.walk_support`

Compare the new height with the floor in the same units. At or below the floor, clamp the character to the floor in the host and use the returned motion with zero vertical speed. A missing or non-finite floor sample leaves the character airborne.

### `lantern.walk_approach`

Move a value toward a target by at most one positive step. Use this to ease eye height between standing and crouching, or to apply a speed limit.

## Measure signed distance from a plane

Take a cross product of two perpendicular directions to form a unit normal. Both planes below represent `z = 2`. A point with `z = 5` lies three units along the normal.

```rustv playground
use lantern;

fn main() {
    let x = lantern.Vec3(1.0, 0.0, 0.0);
    let y = lantern.Vec3(0.0, 1.0, 0.0);
    let normal = lantern.cross(x, y);
    let point = lantern.Vec3(1.0, 0.0, 5.0);
    let first = lantern.Plane(normal, -2.0);
    let second = lantern.plane_new(0.0, 0.0, 2.0, -4.0);
    print(f32_text(lantern.dot3(normal, point)));
    print(f32_text(lantern.plane_distance(first, point)));
    print(f32_text(lantern.plane_distance(second, point)));
}
```

```text
5.0
3.0
3.0
```

### `lantern.cross`

Compute the oriented cross product in three dimensions. Swapping the inputs reverses the result. Parallel inputs yield a zero vector.

### `lantern.dot3`

Sum pairwise component products of two 3D vectors. Use a unit vector as one input to measure the other’s component along it.

### `lantern.Plane`

Construct a plane directly from `normal` and offset `d`. Supply a unit normal when you need the plane equation to return distances in world units.

### `lantern.plane_new`

Build a plane from coefficients `a`, `b`, `c` and `d`. If the normal’s length exceeds 0.0001 the function divides all four coefficients by that length.

### `lantern.plane_distance`

Evaluate the dot product of the plane normal and the point, plus `d`. A unit normal makes the result a signed distance.

## Share an action across devices

Press Space, tap the canvas or press a controller’s bottom button to raise the marker. Use Left or Right to move it on the ground. Hold both directions to stop. The console shows the prompt and prints the name of each new control. Try changing `"ps5"` to `"switchpro"`. Press Escape to finish.

```rustv playground
use lantern;

fn move(lantern.Frame frame, lantern.Input event, f32 x) -> result<option<f32>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let controls = ["Space", "South", "Tap"];
    if event.frame == 0 { print(lantern.action_prompt(controls, "ps5")?); }
    if let some(key) = lantern.first_pressed(event) {
        print(lantern.control_kind(key)?);
        print(key);
    }
    let jump = lantern.action(event, controls)?;
    let left = lantern.action(event, ["Left", "DpadLeft"])?;
    let right = lantern.action(event, ["Right", "DpadRight"])?;
    let idle = lantern.Button(false, false, false);
    let steer = lantern.axis(if jump.down { idle } else { left }, if jump.down { idle } else { right });
    let next = clamp(x + steer * 85.0 * event.dt, 8.0, 184.0);
    lantern.clear(frame, 0x143452);
    lantern.circle(frame, next, if jump.down { 31.0 } else { 82.0 }, 7.0, 0xffcf70)?;
    return ok(some(next));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Controls", 192, 108), 96.0, move);
}
```

```text
Space / Cross / Tap
```

### `lantern.action`

Group a nonempty list of key names, pad buttons, `Tap` or `MouseRight`. The first press activates the action. The last release deactivates it. An unknown name returns an error. See [the full game](../playground.md#play-a-lantern-game) for a rebindable jump.

### `lantern.Button`

Create a button snapshot from three booleans in the order `down`, `pressed` and `released`. Use three false values to supply an idle input while the player has movement disabled.

### `lantern.axis`

Turn two button snapshots into a signed direction. The first alone gives −1, the second alone gives 1, and equal held states give zero.

### `lantern.action_prompt`

Display your bindings in order, separated by ` / `. A face button uses the printed legend for the selected [controller model](../sdl.md#map-a-controller). The action still listens for the same physical button.

### `lantern.control_kind`

Identify a control as `"key"`, `"pad"` or `"pointer"`. A misspelling returns an error.

### `lantern.first_pressed`

Return the name of a newly pressed key, controller button or pointer button, or `none()`. Keys take precedence when multiple devices activate in one tick.

## Adapt movement to a player

Steer with J and L, the up and down keys, the D-pad or the **right** stick.
Squeeze the right trigger to speed up. Try changing `"right"` to `"off"` to
use only the buttons. The first two calls to `rebind` replace the keyboard
controls and keep the D-pad.

```rustv playground
use lantern;

struct Pilot(lantern.MoveBindings controls, f32 x, f32 y, bool boosting);

fn steer(lantern.Frame page, lantern.Input event, Pilot p) -> result<option<Pilot>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let direction = lantern.bound_movement(event, p.controls)?;
    let boost = lantern.trigger(event, "RightTrigger", p.boosting, 0.7, 0.3)?;
    let speed = if boost.down { 130.0 } else { 65.0 };
    let x = clamp(p.x + direction.x * speed * event.dt, 8.0, 184.0);
    let y = clamp(p.y + direction.y * speed * event.dt, 8.0, 100.0);
    lantern.clear(page, 0x173246);
    lantern.circle(page, x, y, 7.0, if boost.down { 0xffcd72 } else { 0x94ede4 })?;
    return ok(some(Pilot(p.controls, x, y, boost.down)));
}

fn main() -> result<unit> {
    let keys = lantern.move_bindings();
    let left = lantern.rebind(keys.left, "J")?;
    let right = lantern.rebind(keys.right, "L")?;
    let pad = lantern.MoveBindings(left, right, keys.up, keys.down, "right", 0.2);
    print(lantern.action_prompt(pad.left, "standard")?);
    let pilot = Pilot(pad, 96.0, 54.0, false);
    return lantern.run(lantern.window("Glide", 192, 108), pilot, steer);
}
```

```text
J / DpadLeft
```

### `lantern.rebind`

Return a new control list. Replace all entries of the new control's family
(keyboard, pointer or gamepad) at the first matching position. If none match,
append the control. The other families keep their order. All old and new names
must be valid. Combine this with `first_pressed` on a settings screen.

### `lantern.move_bindings`

Start with the defaults used by `movement`. They include the arrow keys,
WASD, D-pad and left stick with a radial dead zone of 0.18.

### `lantern.MoveBindings`

Choose the [four direction lists](../api-types.md#lanternmovebindings), stick
and dead zone. Set the stick to `"left"`, `"right"` or `"off"`. The radius
must be in 0 through 0.95. An empty list disables digital input for one
direction. The stick still controls both axes.

### `lantern.bound_movement`

Read a direction with the selected bindings. A held direction takes priority
over either stick. Opposing buttons cancel and diagonals have unit length.
Invalid controls, stick names or radii return an error.

### `lantern.trigger`

Treat `"LeftTrigger"` or `"RightTrigger"` as a button with two thresholds.
Pass last frame’s `down` flag. Pressure at or above the press threshold
activates the button. Pressure at or below the release threshold releases it.
This keeps a slightly uneven squeeze from causing extra presses. Use
`0 <= release_at < press_at <= 1`.

## Steer a marker in a window

Focus the canvas and use the arrow keys, WASD or a gamepad. Hold Space to enlarge the marker, release it to restore its size and press Escape to close. A key repeat or release turns the marker white for one frame. Movement uses the elapsed seconds in `event.dt` to keep speed independent of frame rate.

```rustv playground
use lantern;

fn tick(lantern.Frame frame, lantern.Input event,
        lantern.Vec2 point) -> result<option<lantern.Vec2>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let delta = lantern.scale(lantern.movement(event), 70.0 * event.dt);
    let mut next = lantern.add(point, delta);
    next.x = clamp(next.x, 10.0, 182.0);
    next.y = clamp(next.y, 10.0, 98.0);
    let radius = if lantern.down(event, "Space") { 10.0 } else { 6.0 };
    let flash = lantern.repeated(event, "Space") || lantern.released(event, "Space");
    let ink = if flash { 0xffffff } else { 0xffcc72 };
    lantern.clear(frame, 0x172642);
    lantern.circle(frame, next.x, next.y, radius, ink)?;
    return ok(some(next));
}

fn main() -> result<unit> {
    let mut window = lantern.window("Marker", 192, 108);
    window.scale = 3;
    let icon = hex"ffcc72ff172642ff172642ffffcc72ff";
    window = lantern.with_icon(window, 2, 2, icon)?;
    return lantern.run(window, lantern.Vec2(96.0, 54.0), tick);
}
```

The 16 bytes describe a two-by-two checkerboard of gold and navy pixels. The playground checks the icon data and leaves the browser tab icon alone. Remove the last byte to see the size check fail before the first frame.

### `lantern.window`

Construct settings for a window with a logical width and height. The defaults include scale 1, 60 frames per second and audio off. Set fields on a mutable local before calling `lantern.run`. Native scale ranges from 1 to 16 and the scaled sides must fit within 16,384.

For a desktop tool, set `adaptive` to true to follow the window as it resizes. Read `lantern.width(page)` and `lantern.height(page)` for layout in the same units as pointer events. Redraw when `event.resized` is true, including on the first frame or after a display density change. A snapshot contains the underlying physical pixels. Web builds, recording, and playback retain the initial logical size.

The native window has standard decorations by default. Set `min_width` and `min_height` together to establish a minimum window size. A tool with its own title bar can set `borderless` to true, choose a top-left draggable area with `drag_width` and `drag_height`, and use `resize_border` for a resize handle up to 64 pixels wide. Both dimensions of each region default to zero and otherwise range from 1 to 8,192. Keep title bar buttons outside the drag area.

### `lantern.with_icon`

Return updated window settings with a desktop icon from raw RGBA8 bytes. The icon needs exactly four bytes per pixel and sides between 1 and 1,024. Platforms that manage icons externally retain their usual icon.

### `lantern.run`

Start one main-thread window loop with an initial state and a named function or [inline callback](../language.md#inline-callbacks). Each update receives the frame, current input and state. Return `ok(some(next))` to continue, `ok(none())` to close or `err(message)` to fail. A window close also ends the loop.

An inline update can also change captured variables, just like [a sketch](../lantern-sketch.md#keep-a-score-between-frames). Keep values that belong together in the state record so you can reset them together.

For buttons, check `event.clicked` and test `event.click_x` and `event.click_y` against the button bounds. These coordinates preserve the release position if the pointer moves again before the update. The current pointer position is always in `event.mouse_x` and `event.mouse_y`. On updates without a click both pairs are equal.

### `lantern.movement`

Combine arrows, WASD and D-pad input into a normalized direction. Digital input takes priority, even when opposite directions cancel. Otherwise the left stick provides analog motion with a radial dead zone of 0.18.

### `lantern.down`

Test whether a named keyboard key is held during this update. Use this for continuous actions such as changing speed.

### `lantern.pressed`

Detect a key press on the current update. A held key does not trigger a new press on every frame.

### `lantern.repeated`

Detect a keyboard repeat event from the platform during this update. To erase one character on the initial press and keep erasing while the key repeats, use `lantern.pressed(event, "Backspace") || lantern.repeated(event, "Backspace")`. Input recordings preserve these events independently of the current keyboard settings.

### `lantern.released`

Detect a key’s transition to the released state on this update. Check each frame to avoid missing the transition.

## Edit a form in a window

The [UI module](ui.md) owns interaction state. Lantern converts input and paints it. Click in the box or press Tab to focus it. Clear the name and press Enter to reveal the required-field warning. Turn on `text_input` for keyboard input and input methods.

```rustv playground
use lantern;
use std forms;
use std layout;
use std ui;

fn update(lantern.Frame page, lantern.Input e, ui.Panel old) -> result<option<ui.Panel>> {
    if lantern.pressed(e,"Escape") { return ok(none()); }
    let panel = lantern.panel_input(old,e)?;
    let colors = lantern.panel_style(true);
    let style = lantern.PanelStyle(colors.surface,colors.ink,colors.muted,
        colors.border,colors.hover,0x8edeff,colors.on_accent,colors.warning,colors.selection);
    lantern.clear(page,0x142633);
    lantern.draw_panel(page,panel,style)?;
    if ui.action(panel) == some("ok") {
        print(forms.value(ui.model(panel),"name")?);
    }
    ok(some(panel))
}

fn main() -> result<unit> {
    let form = forms.create([forms.required(forms.input("name","Name","Ada",28))])?;
    let input = ui.control("name",layout.Rect(16,12,220,64));
    let button = ui.submit("ok","Confirm",layout.Rect(16,86,220,32));
    let mut window = lantern.window("Guest",252,134);
    window.text_input = true;
    window.preedit = true;
    lantern.run(window,ui.panel(form,[input,button])?,update)
}
```

### `lantern.panel_input`

Convert one frame of pointer, keyboard, committed text and clipboard input into a UI step. The pointer uses the release position for a click and the current sample for a drag. Tab or Shift+Tab changes focus. Enter accepts a field or activates a button. Escape clears focus. Ctrl or the platform command key enables word editing, selection and clipboard shortcuts. Paste inserts committed text. Cut removes selected text only after the clipboard accepts it.

### `lantern.panel_style`

Return a light or dark panel palette. Pass true for a dark background. Change colors on a mutable copy to match the rest of the app.

### `lantern.PanelStyle`

Build a palette from control background, text, secondary text, border, hover, accent, text on the accent, warning and selection colors in that order. Colors are RGB integers.

### `lantern.draw_panel`

Draw every control in order with the built-in comfortable face. Field bounds include the caption, input and a line for a hint or warning. Reserve at least 56 by 54 logical pixels for fields and 24 by 22 for buttons. Each side can be at most 8,192 with right and bottom edges at most 16,384. Use wider boxes for longer labels. Choice controls cycle forward when clicked, or backward on the left third. Text uses fixed-width scalar positions. For a custom font or complex shaping, pair `ui.step` with your own drawing and hit testing.

## Preview an input method

Set both `window.text_input` and `window.preedit` before starting
[the form above](#edit-a-form-in-a-window). Try converting a name in
the focused field. The panel underlines the temporary text at the
selection. The draft stays unchanged until the input method commits.
Scrolling or scaling a view moves the candidate area with the caret.
Losing window focus cancels the preview.

`lantern.panel_input`, `view_input`, `display_input` and `desktop_input`
handle the conversion. Avoid sending `event.text` to the same field
again. The fixed panel face has limited glyph coverage. For a custom
editor choose a [font stack](#draw-a-proportional-label-in-a-cell) that covers the
language you need and measure its advances.

For a custom editor, read `event.preedit_enabled` to see whether Lantern
accepted the request. The browser and older engines use the system
preview. In a native editor, apply committed `event.text` first. Then
draw `event.preedit` at the current insertion point. The offsets
`event.preedit_anchor` and `event.preedit_caret` count Unicode scalars
in that preview. `event.preedit_changed` stays true for one update on a
change or cancellation. An empty preview ends the conversion. Ignore
navigation and submit keys while the input method is handling them.

A recording stores committed text and key events. It omits preview
strings. Playback ignores any live composition. Use test data when
sharing a recording.

This small label appends to the end of a name. It gives the input
method a row of 28 cells. Press Return after confirming a conversion
to print the name and close the window. Escape closes it without saving.

```rustv playground
use lantern;
use std text;

fn append_name(lantern.Frame page, lantern.Input e, text saved) -> result<option<text>> {
    let name = text.take_chars(saved + e.text, 28);
    let start = text.char_count(name);
    let part = text.take_chars(e.preedit, 28 - start);
    let n = text.char_count(part);
    let pos = if e.preedit_caret < n { e.preedit_caret } else { n };
    let _ = lantern.set_text_input_area(e, 12, 16, 196, 18, (start + pos) * 7)?;
    lantern.clear(page, 0x112536);
    lantern.label(page, 12.0, 16.0, name + part, 0xf8e3ad, lantern.typeface("comfortable", 1))?;
    let editing = e.preedit != "" || e.preedit_changed;
    if !editing && lantern.pressed(e, "Escape") { return ok(none()); }
    if !editing && lantern.pressed(e, "Return") {
        print(name);
        return ok(none());
    }
    ok(some(name))
}

fn main() -> result<unit> {
    let mut w = lantern.window("Guest name", 220, 50);
    w.text_input = true;
    w.preedit = true;
    lantern.run(w, "", append_name)
}
```

### `lantern.set_text_input_area`

Call `lantern.set_text_input_area(event, x, y, width, height, offset)?`
from the current update. Pass the visible text row in logical pixels
and the horizontal caret offset from its left edge. The offset may
equal the row width. Empty or overflowing rectangles and larger
offsets return an error on an enabled desktop editor.

The result is true when Lantern queues the request. The desktop can
override the position. If `event.preedit_enabled` is false the function
returns false and leaves placement to the system. The form helpers
already queue placement for a focused, visible editor.

## Scroll in a window

The title and notes below move within a fixed document area. Tab between them, drag the thumb, page down, or scroll with the pointer inside the document. The save action stays in place. Try saving before entering a title. The first invalid field comes back into view.

```rustv playground
use lantern;
use std forms;
use std layout as l;
use std ui;

fn frame(lantern.Frame page, lantern.Input e, ui.View v) -> result<option<ui.View>> {
    if lantern.pressed(e, "Escape") { return ok(none()); }
    let next = lantern.view_input(v, e)?;
    let p = ui.view_panel(next);
    if ui.action(p) == some("save") {
        print(forms.value(ui.model(p), "title")?);
    }
    lantern.clear(page, 0xe8f2f5);
    lantern.draw_view(page, next, lantern.panel_style(false))?;
    ok(some(next))
}

fn main() -> result<unit> {
    let form = forms.create([
        forms.required(forms.input("title", "Title", "", 24)),
        forms.memo("notes", "Notes", "A short walk", 200)
    ])?;
    let p = ui.panel(form, [
        ui.control("title", l.Rect(0, 0, 220, 64)),
        ui.control("notes", l.Rect(0, 72, 220, 120)),
        ui.submit("save", "Save", l.Rect(10, 158, 238, 32))
    ])?;
    let pane = ui.Pane("body", "", l.Rect(10, 10, 238, 136), l.Size(224, 192), ["title", "notes"]);
    let mut w = lantern.window("Notebook", 258, 200);
    w.text_input = true;
    w.preedit = true;
    lantern.run(w, ui.view(p, [pane])?, frame)
}
```

### `lantern.view_input`

Update a [scrollable form](ui.md#scroll-a-form) from one Lantern frame. Panel keyboard and clipboard controls still work. Scroll by 48 logical pixels per wheel unit. Page Up and Page Down move one page. Hold Shift for horizontal movement. Slider thumbs stay nine pixels inside the control. Enable `window.text_input` for editable forms.

### `lantern.draw_view`

Paint visible controls and scrollbars using the panel style. Partial controls use a transparent frame only as large as the visible region. The field and button size limits from `lantern.draw_panel` still apply. Offscreen content coordinates can exceed the size of a drawing surface.

## Draw a scaled form

Try [Night Pass](../lantern.md#change-display-settings-during-an-edit) to
adjust the scale and contrast as you edit a visitor pass. In this shorter
example, the controls, text and scrollbars grow together at 150%. Press Enter to submit or Escape to close.

```rustv playground
use lantern;
use std forms;
use std layout as l;
use std ui;

struct Visit(ui.View view, ui.Display display);

fn frame(lantern.Frame page, lantern.Input e, Visit state) -> result<option<Visit>> {
    if lantern.pressed(e,"Escape") { return ok(none()); }
    let d = state.display;
    let next = lantern.display_input(state.view,d,e)?;
    let panel = ui.view_panel(next);
    if ui.action(panel)==some("@submit") {
        print(forms.value(ui.model(panel),"name")?);
    }
    let colors = lantern.display_style(d);
    lantern.clear(page,colors.surface);
    lantern.text(page,16.0,12.0,2,"Studio visit",colors.ink)?;
    lantern.draw_display(page,next,d)?;
    ok(some(Visit(next,d)))
}

fn main() -> result<unit> {
    let plan = forms.design("Visit","Book",[
        forms.required(forms.input("name","Name","",24)),
        forms.toggle("tour","Guided tour",true)
    ],[])?;
    let d = ui.display(l.Rect(16,48,432,336),ui.Theme::Dark,150,false)?;
    let view = ui.display_form(plan,d)?;
    let mut w = lantern.window("Studio visit",464,400);
    w.text_input = true;
    w.preedit = true;
    lantern.run(w,Visit(view,d),frame)
}
```

### `lantern.display_input`

Update a view from one frame of window input. Pass the display used to
[lay out the form](ui.md#scale-a-form). Text selection, slider drags,
clicks and wheel scrolling use the same grid as drawing. Losing window
focus cancels a drag. Set `window.text_input` for editable controls.

### `lantern.display_style`

Read the display's `PanelStyle` to draw matching headers and labels.
The high contrast palette uses white text on black with yellow accents.

### `lantern.draw_display`

Paint the view on a logical surface, then scale it into the exact screen
rectangle. The destination must fit on the frame. Pixels outside the
rectangle are left untouched. Call `ui.resize_form` when changing scale
or dimensions to keep the current draft and selection.

## Put a dialog above a form

Click Settings, then click the field to open its choices. The arrow keys and Enter also work. Escape dismisses one layer at a time, then closes the example. With a menu open, the example uses the standalone popup painter over a plain preview. On other frames the desktop paints every layer.

```rustv playground
use lantern as art;
use std ui;
use std layout as l;
use std forms as f;

fn settings() -> result<ui.View> {
    let data = f.create([f.choice("paper","Paper","p",[("p","Portrait"),("l","Landscape")])])?;
    let p = ui.panel(data,[
        ui.control("paper",l.Rect(94,104,180,64)),
        ui.button("done","Done",l.Rect(94,188,180,32))
    ])?;
    ui.view(p,list<ui.Pane>())
}

fn frame(art.Frame page, art.Input e, ui.Desktop old) -> result<option<ui.Desktop>> {
    if art.pressed(e,"Escape") && is_none(ui.popup(old)) && ui.front(old).name=="" {
        return ok(none());
    }
    let mut d = art.desktop_input(old,e,e.frame*20)?;
    let layer = ui.front(d);
    let action = ui.action(ui.view_panel(layer.view));
    if action == some("settings") { d = ui.push_dialog(d,"Settings",settings()?)?; }
    if action == some("done") { d = ui.close_dialog(d)?; }
    let style = art.panel_style(true);
    art.clear(page,0x142333);
    if is_some(ui.popup(d)) {
        art.draw_view(page,ui.front(d).view,style)?;
        art.draw_popup(page,d,style)?;
    } else {
        art.draw_desktop(page,d,style)?;
    }
    ok(some(d))
}

fn main() -> result<unit> {
    let data = f.create(list<f.Field>())?;
    let p = ui.panel(data,[ui.button("settings","Settings",l.Rect(12,12,140,34))])?;
    let desktop = ui.desktop(ui.view(p,list<ui.Pane>())?,l.Rect(0,0,368,276),28)?;
    let mut w = art.window("Paper",368,276);
    w.fps = 50;
    w.text_input = true;
    art.run(w,desktop,frame)
}
```

### `lantern.desktop_input`

Route one frame of keyboard, text, wheel, clipboard and pointer input to a [desktop](ui.md#open-a-menu-or-dialog). Pass elapsed milliseconds for prefix search. Enable text input on the window. While a menu is open, cut and copy cannot affect selected text beneath it.

### `lantern.draw_desktop`

Draw views from back to front. Each dialog dims the underlying content and uses its name as a title when there is room. Leave 46 pixels above and 16 pixels around its controls for the title and padding. An open popup is drawn last.

### `lantern.draw_popup`

Paint just the open menu on top of a custom scene. A 26-pixel row suits a single label with a check mark and a right-aligned hint. When space runs out, the renderer clips text and hides hints or check marks before reducing the label. A bar indicates how much of a long list is visible.

## Browse a table

This example can navigate one million virtual records. Click a cell and press Page Down, drag the scrollbar, or hold Shift while moving with the arrow keys. Only visible rows need display strings. See the [data grid guide](datagrid.md) for keyboard commands and ordering.

```rustv playground
use lantern;
use std datagrid as d;
use std layout as l;

fn update(lantern.Frame page, lantern.Input e, d.Grid old) -> result<option<d.Grid>> {
    if lantern.pressed(e,"Escape") { return ok(none()); }
    let grid = lantern.table_input(old,e);
    let view = d.window(grid);
    let rows = [for i in view.first..view.end {
        [int_text(i),int_text(10 + i % 30)]
    }];
    lantern.clear(page,0x172f38);
    lantern.draw_table(page,grid,rows,lantern.panel_style(true))?;
    ok(some(grid))
}

fn main() -> result<unit> {
    let columns = [d.Column("Reading",l.flex(96,1),false),d.Column("Depth",l.flex(96,1),false)];
    let grid = d.create(l.Rect(16,16,260,224),28,columns,1000000)?;
    lantern.run(lantern.window("Stream",292,256),d.focus(grid,true),update)
}
```

### `lantern.table_input`

Pass a grid and the current input snapshot once per frame. Convert the panel key bindings, pointer state and Page Up or Page Down to table actions. The platform shortcut key sets the word flag. Use the resulting sort request and viewport to choose rows before drawing. When a table shares a window with a form, deliver traversal keys only to the focused widget. [Signal Desk](../../examples/lantern/signal_desk.rv) also shows how to give a [batch review](datagrid.md#review-a-batch-of-changes) exclusive input until the user confirms or returns to the table.

### `lantern.draw_table`

Supply exactly one list of strings per visible row, one string per column and a panel palette. Validate the data shape and drawing bounds before painting. Use rows at least 22 pixels high and columns at least 19 pixels wide, or 33 for sortable headings. The table fits within 8192 by 8192 logical pixels with both far edges at or below 16384. The built-in face crops each line to whole glyphs. The active cell, selection and hovered cell share the input geometry.

## Choose from a menu

Use the arrows, W and S or a gamepad to move. Press Return or Space
to accept, or tap a row. The meter remembers the last choice. Press
Escape to close the window.

```rustv playground
use lantern as art;
use std math;

struct Picker(art.Menu view, int level);

fn tick(art.Frame page, art.Input event, Picker previous) -> result<option<Picker>> {
    if art.pressed(event, "Escape") { return ok(none()); }
    let view = art.menu_input(previous.view, event)?;
    let level = option_unwrap_or(view.choice, previous.level);
    let fill = math.from_int(level + 1) / 3.0;
    art.clear(page, 0x1c203b);
    art.draw_menu(page, view, 1, 0x303159, 0xffedc5, 0xffce68)?;
    art.draw_meter(page, art.Vec2(16.0, 84.0), 112, 6, fill, 0x303159, 0x7ae9cf)?;
    return ok(some(Picker(view, level)));
}

fn main() -> result<unit> {
    let start = art.menu(art.Vec2(16.0, 10.0), 112, 22, ["COVE", "RIDGE", "PEAK"])?;
    let down = art.menu_step(start, false, true, false, none())?;
    let view = art.Menu(start.layout, start.labels, down.selected, none());
    return art.run(art.window("Choose a trail", 144, 100), Picker(view, 0), tick);
}
```

### `lantern.menu`

Start on row zero. Supply a position, button width, row height and a
nonempty list of labels. Dimensions follow `tile_bounds`.

### `lantern.Menu`

Restore a [menu](../api-types.md#lanternmenu) with one column, one row
per label and a zero-based selection. A choice lasts one update.

### `lantern.menu_step`

Advance using up, down, confirm and an optional tap position. Movement
wraps at both ends. Opposite directions cancel. A tap inside the menu
selects and activates that row first. Use this for custom controls and tests.

### `lantern.menu_input`

Read the arrow keys, W/S, D-pad and left stick. Return, Space, South and
Start confirm. A primary click or tap also works.

### `lantern.draw_menu`

Center each label at the chosen pixel font scale. Supply the normal
background, text and highlight colors. The selected row uses the background
color for its text. A label that exceeds its row returns an error.

### `lantern.draw_meter`

Draw a horizontal bar at a position with a width, height and two colors.
The fraction must be finite. Values below zero draw an empty track and
values above one fill it.

## Touch, pens and gestures

Drag the gold dot with a mouse or a fingertip. On a touchscreen, spread two fingers and watch the dark circle grow. On a pen display, vary the size of each dot by pressing harder. Press Escape to finish. [Rose Window](../index.html#play/rose) uses the same input to turn and resize the petals.

```rustv playground
use lantern;

fn paint(lantern.Frame page, lantern.Input event, f32 size) -> result<option<f32>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let input = lantern.gesture(event);
    let hand = if input.count == 0 {
        lantern.Gesture(1, 112.0, 63.0, 0.0, 0.0, 1.0, 0.0)
    } else { input };
    let radius = clamp(size * hand.zoom, 6.0, 48.0);
    lantern.clear(page, 0x101932);
    lantern.circle(page, hand.x, hand.y, radius, 0x274773)?;
    for tip in lantern.contacts(event) {
        if tip.down {
            let ink = if tip.eraser { 0x101932 } else { 0xffce78 };
            lantern.circle(page, tip.x, tip.y, 3.0 + tip.pressure * 9.0, ink)?;
        }
    }
    return ok(some(radius));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Pinch", 224, 126), 20.0, paint);
}
```

### `lantern.contacts`

Read the contacts in this update, including taps and canceled strokes. The left mouse button supplies a fallback contact when there are no direct contacts. Track each stroke by ID. Read [the contact fields and replay format](../lantern.md#read-individual-contacts).

### `lantern.gesture`

Combine all held contacts into a center, motion, scale and clockwise rotation. Multiply by `zoom` and add `rotation` once per update.

### `lantern.Gesture`

Create a gesture with an explicit count, center, displacement, zoom and rotation. A stationary point has zero motion and rotation and a zoom of 1. For example, `lantern.Gesture(1, 12.0, 25.0, 0.0, 0.0, 1.0, 0.0)` describes a point at (12, 25).

## Pinch and turn a map

Drag the triangle around the frame. On a touchscreen, spread two fingers
to zoom and turn them to rotate the triangle. Press R to return home.

```rustv playground
use lantern as art;
use std seq;

fn main() -> result<unit> {
    let route = [art.Vec2(-52.0, 24.0), art.Vec2(8.0, -31.0), art.Vec2(46.0, 36.0)];
    let home = art.Camera2(art.Vec2(0.0, 0.0), art.Vec2(112.0, 63.0), 1.0, 0.0);
    return art.run(art.window("Map", 224, 126), home, |p, e, view| {
        if art.pressed(e, "Escape") { return ok(none()); }
        let next = if art.pressed(e, "R") { home }
            else { art.gesture_camera(view, art.gesture(e), 0.5, 4.0) };
        let points = seq.map(route, |spot| art.world_to_screen(next, spot));
        art.clear(p, 0x192243);
        art.stroke(p, points, true, 0x89e3d9)?;
        for pin in points { art.circle(p, pin.x, pin.y, 4.0, 0xffd589)?; }
        return ok(some(next));
    });
}
```

### `lantern.gesture_camera`

Move a [2D camera](#keep-a-map-under-the-pointer) by the gesture's
displacement, then apply its zoom and rotation about the new contact
center. Set positive minimum and maximum zoom levels. A held mouse button
drags the view. Two or more contacts can also zoom and turn it.
An empty gesture, invalid camera or invalid limits leave the view unchanged.

## Inspect gamepad input

Connect a gamepad and move either stick. The dots show the two filtered stick positions. The right trigger changes the background. The lower face button changes the dot size and prints press and release events. Escape closes the example.

```rustv playground
use lantern;

fn inspect(lantern.Frame page, lantern.Input input, int state) -> result<option<int>> {
    if lantern.pressed(input, "Escape") { return ok(none()); }
    let left = lantern.left_stick(input, 0.2);
    let right = lantern.right_stick(input, 0.2);
    let trigger = lantern.gamepad_axis(input, "RightTrigger");
    let held = lantern.gamepad_down(input, "South");
    if lantern.gamepad_pressed(input, "South") { print("Pressed"); }
    if lantern.gamepad_released(input, "South") { print("Released"); }
    lantern.clear(page, if trigger > 0.5 { 0x295449 } else { 0x172642 });
    let size = if held { 8.0 } else { 4.0 };
    lantern.circle(page, 48.0 + 30.0 * left.x, 48.0 + 30.0 * left.y, size, 0xffcb68)?;
    lantern.circle(page, 144.0 + 30.0 * right.x, 48.0 + 30.0 * right.y, size, 0x69ddb9)?;
    return ok(some(state));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Sticks", 192, 96), 0, inspect);
}
```

### `lantern.left_stick`

Return the left joystick vector after applying a radial dead zone. The result is zero without input. Positive y points downward.

### `lantern.right_stick`

Return a filtered two-axis vector for the right joystick. Use a fractional dead zone to reject small movements around the center.

### `lantern.gamepad_axis`

Read a named control such as `LeftX`, `RightY` or `RightTrigger`. Stick values range from −1 to 1 and triggers from 0 to 1. Missing axes return zero.

### `lantern.gamepad_down`

Test a held gamepad button by physical name such as `South`. Missing buttons give false. Virtual trigger buttons activate at 0.5.

### `lantern.gamepad_pressed`

Detect a gamepad button press during this update. Use it for one-shot actions while a player holds the button.

### `lantern.gamepad_released`

Detect a gamepad button release during this update. Without an available input the result is false.

## Edit a name

Focus the canvas and type a name. Move the caret with Left, Right, Home
or End. Try Backspace and Delete, then press Return to print the name.
On a phone, tap **Game text**, type a few letters and choose **Enter**.
This sends the text and confirmation in one update. **⌫** erases a
character in the game. The field holds up to 16 Unicode scalars.

The built-in pixel font shows `?` for missing glyphs. Check the console
after pressing Return to see the original text, including accents and
emoji. For native drawing with a larger alphabet, see
[font stacks](#draw-a-proportional-label-in-a-cell).

```rustv playground
use lantern as art;
use std text;

fn main() -> result<unit> {
    let mut window = art.window("Who is playing?", 240, 84);
    window.text_input = true;
    return art.run(window, art.TextEntry("Fern", 4), |page, e, field| {
        if art.pressed(e, "Escape") { return ok(none()); }
        let next = art.edit_text(e, field, 16);
        if art.pressed(e, "Return") { print(f"Hello, {next.value}!"); }
        art.clear(page, 0x191e38);
        art.text(page, 16.0, 12.0, 1, "PLAYER NAME", 0x90edd1)?;
        art.rounded_rect(page, 10.0, 28.0, 220, 32, 6, 0x37395f)?;
        art.text(page, 18.0, 37.0, 2, next.value, 0xffe9b8)?;
        let prefix = text.take_chars(next.value, next.cursor);
        let size = art.measure(prefix, 2)?;
        let x = 18.0 + size.x;
        art.line(page, x, 35.0, x, 51.0, 0xffffff)?;
        return ok(some(next));
    });
}
```

### `lantern.TextEntry`

Create a line of text and its cursor position. Use `lantern.TextEntry("", 0)`
for an empty field or `lantern.TextEntry(name, text.char_count(name))`
to start at the end. The cursor counts scalars. A combining accent has
its own position.

### `lantern.edit_text`

Pass the current input, the previous entry and the maximum number of
scalars. The returned entry is the state for the next update. The helper
first clamps the length and cursor, then handles navigation, deletion and
committed text in that order. Left, Right, Backspace and Delete also
respond to key repeats. Inserting a word keeps the existing suffix and
drops control characters. A zero limit clears the entry.

Enable text input on the window or use `lantern.set_text_input`. Update
only the focused field. The helper leaves drawing and confirmation to
the program. For lower-level edits see [text at a cursor](text.md#edit-a-name-at-a-cursor).

## Edit a selection with the keyboard

Use a [line with a selection](editing.md) for a search box. Here Shift with an arrow extends the selection. Control or Command with an arrow moves by words. Select all, then type to replace the current query.

```rustv playground
use lantern;
use std editing;

fn main() -> result<unit> {
    let mut window = lantern.window("Search", 264, 88);
    window.text_input = true;
    let initial = editing.select("summer", 0, ~0);
    return lantern.run(window, initial, |page, event, line| {
        if lantern.pressed(event, "Escape") { return ok(none()); }
        let next = lantern.edit_line(event, line, 18)?;
        lantern.clear(page, 0x101827);
        lantern.text(page, 16.0, 12.0, 1, "FILTER", 0x66dec1)?;
        lantern.rounded_rect(page, 10.0, 28.0, 244, 32, 5, 0x263952)?;
        lantern.text(page, 18.0, 37.0, 2, next.value, 0xf5e4bc)?;
        let chosen = editing.selected(next);
        if chosen != "" { lantern.text(page, 16.0, 68.0, 1, f"Selected {chosen}", 0x93ccff)?; }
        return ok(some(next));
    });
}
```

### `lantern.edit_line`

Handle committed text, arrows, Home, End, Backspace, Delete, selection and keyboard shortcuts in the focused field. Only inserted text is limited. Read the returned line for the next frame. Handle Tab, Escape and Return in your application. On supported desktops the helper queues copy or cut when the user requests it. Other targets retain the selected text on cut.

## Copy from a read-only view

For a read-only label you can offer a copy shortcut without enabling text input. The label stays in place. On a supported desktop, press Control or Command with C to queue the write.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let window = lantern.window("Selected label", 256, 64);
    return lantern.run(window, "Station Road", |page, event, label| {
        if lantern.pressed(event, "Escape") { return ok(none()); }
        if lantern.pressed(event, "C") && lantern.copy_selection(event, label)? {
            print("Copy requested");
        }
        lantern.clear(page, 0x101827);
        lantern.text(page, 16.0, 24.0, 2, label, 0xf5e4bc)?;
        return ok(some(label));
    });
}
```

### `lantern.copy_selection`

For a custom editor, call `lantern.copy_selection(event, chosen)?` to request a desktop clipboard write during a Control or Command C or X key press. It returns true when queued. An empty selection, an unrelated frame or a target without clipboard support returns false. This operation never reads the clipboard. The platform applies accepted writes after a successful callback. Avoid issuing a second request when using `lantern.edit_line`.

## Capture typed characters

Focus the canvas and type, or submit a whole word in the text box.
The first update enables text input. Later updates display the last
committed text and print each new fragment in the console. Press Enter
to close the field, then tap the canvas to type again. Press Escape to
finish.

```rustv playground
use lantern;

fn typing(lantern.Frame page, lantern.Input event, text last) -> result<option<text>> {
    if event.frame == 0 || event.left_pressed { lantern.set_text_input(event, true)?; }
    if lantern.pressed(event, "Return") { lantern.set_text_input(event, false)?; }
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let mut line = last;
    if event.text != "" {
        line = event.text;
        print(line);
    }
    lantern.clear(page, 0x142037);
    lantern.text(page, 12.0, 18.0, 2, line, 0xffdb88)?;
    return ok(some(line));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Typing", 224, 64), "Type here", typing);
}
```

### `lantern.set_text_input`

Enable or disable committed text input for the window. Read resulting
text from `event.text` during updates. The command needs a current input
handle. In the playground and exported HTML, disabling text input closes
the box and discards its unsubmitted draft. The text submitted alongside
Return is still available in that update.

## Control native window devices

Run with a native Lantern SDK. Press X to maximize or restore, N to minimize, F to toggle fullscreen and M to toggle mouse capture. Enter starts text input. The lower gamepad button triggers a short vibration. Escape exits. Device requests must use the current update’s input handle.

```rustv
use lantern;

fn devices(lantern.Frame frame, lantern.Input event, int state) -> result<option<int>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    if lantern.pressed(event, "F") { lantern.set_fullscreen(event, !event.fullscreen)?; }
    if lantern.pressed(event, "X") { lantern.set_maximized(event, !event.maximized)?; }
    if lantern.pressed(event, "N") { lantern.minimize(event)?; }
    if lantern.pressed(event, "M") { lantern.capture_mouse(event, !event.captured)?; }
    if lantern.pressed(event, "Return") { lantern.set_text_input(event, true)?; }
    if event.text != "" { print(event.text); }
    if lantern.gamepad_pressed(event, "South") { lantern.rumble(event, 0.2, 0.4, 100)?; }
    lantern.clear(frame, 0x172642);
    lantern.text(frame, 12.0, 12.0, 1, "F FULLSCREEN   M MOUSE   ESC EXIT", 0xf5dc95)?;
    lantern.text(frame, 12.0, 28.0, 1, "X MAXIMIZE    N MINIMIZE", 0xf5dc95)?;
    return ok(some(state));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Devices", 256, 96), 0, devices);
}
```

### `lantern.set_fullscreen`

Request fullscreen or windowed presentation for the native window. Use the current input’s `fullscreen` flag when toggling. A stale input or full command queue returns an error.

### `lantern.set_maximized`

Request a maximized desktop window or restore its previous size. Use `lantern.set_maximized(event, !event.maximized)?` for a toggle. The native request is submitted only when the update succeeds.

### `lantern.minimize`

Ask the desktop to minimize the current window. The next update reports the platform state in `event.minimized`. A stale input or a full command queue returns an error.

### `lantern.capture_mouse`

Request relative mouse capture on the native window. Inspect `captured` and read `mouse_dx` and `mouse_dy` on subsequent updates. Pass false to release capture.

### `lantern.rumble`

Queue a native controller vibration using low and high motor strengths between zero and one. The duration is in milliseconds and cannot exceed 5,000. Invalid values fail.

## Keep time through a long frame

At 120 beats per minute each beat takes half a second. The last update
here takes a whole second. Both beats count, even though the game draws
only once. Change that delay to `0.25` and watch the phase instead.

```rustv playground
use lantern;
use std seq;

fn show(lantern.BeatClock clock) {
    let note = seq.cycle_at(["C", "D", "E", "G"], clock.beat);
    if let some(name) = note {
        print(f"{clock.beat} {name}  phase {clock.phase:.2}  pulses {clock.pulses}");
    }
}

fn main() -> result<unit> {
    let mut clock = lantern.metronome(120)?;
    show(clock);
    for seconds in [0.25, 0.25, 1.0] {
        clock = lantern.advance_beats(clock, seconds)?;
        show(clock);
    }
    // Double the tempo without losing our place in the melody.
    let fast = lantern.BeatClock(240, clock.beat, clock.phase, 0);
    show(lantern.advance_beats(fast, 0.25)?);
    return ok(());
}
```

```text
0 C  phase 0.00  pulses 1
0 C  phase 0.50  pulses 0
1 D  phase 0.00  pulses 1
3 G  phase 0.00  pulses 2
4 C  phase 0.00  pulses 1
```

### `lantern.BeatClock`

Keep this value in your game state. `bpm` is the tempo, `beat` counts
from zero and `phase` measures progress from zero up to but excluding
one. `pulses` counts beats that started during the latest update.

### `lantern.metronome`

Start on beat zero with one pulse so the first note can play immediately.
The tempo must be a positive integer. For a backing track made with
`lantern.melody`, use the same tempo in both calls.

### `lantern.advance_beats`

Pass the previous clock and elapsed seconds, usually `event.dt`. The
function counts all crossed beats in constant time. A negative or
nonfinite time step, invalid tempo or phase, or an overflowing beat
counter returns an error. See how [Moon Garden](../lantern-music.md#keep-the-melody-in-time)
uses the newest pulse to play a chord.

## Prepare notes and melodies

Use a pitch name, a plus-separated chord and a short melody. The example prints the frequency of A4 and the durations of the two clips. Preparing sounds is independent of playback. The [music guide](../lantern-music.md) explains the score notation.

```rustv playground
use lantern;

fn main() -> result<unit> {
    print(f32_text(lantern.pitch("A4")?));
    let chord = lantern.note("bell", "C4+E4+G4", 0.5)?;
    let phrase = lantern.melody("pluck", "C4 E4 | G4 .", 120)?;
    print(f32_text(lantern.sound_seconds(chord)));
    print(f32_text(lantern.sound_seconds(phrase)));
    return ok(());
}
```

```text
440.0
0.5
2.0
```

### `lantern.pitch`

Convert a note name into hertz. Use A through G, an optional sharp or flat and an octave from 0 to 8. For example, `A4` gives 440. Invalid notes return errors.

### `lantern.note`

Synthesize one pitch or up to six pitches joined by plus signs for 0.01 through 8 seconds. Choose `sine`, `triangle`, `square`, `saw`, `bell` or `pluck`. Unknown instruments or invalid notes fail.

### `lantern.melody`

Synthesize a space-separated score at 30 through 480 beats per minute. A dot is a rest and a vertical bar separates measures without consuming a beat. Scores are limited to 8,192 bytes and 32 seconds.

[Paint a melody](../lantern-music.md#paint-a-melody) in the playground
to hear a loop and save a WAV. Use [`std music`](music.md) to transpose
the score or find the notes playing on a given beat.

### `lantern.sound_seconds`

Return the duration of a prepared clip in seconds at its original playback rate. A playback rate change affects the voice’s elapsed time.

## Decode recorded samples

Use a small complete mono WAV file and the equivalent raw PCM samples. The first buffer includes the RIFF header. The second supplies its format, channel count and rate separately. Both should decode to clips of the same length.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let wav = hex"524946462c00000057415645666d7420100000000100010044ac00008858010002001000646174610800000000000010000000f0";
    let clip = lantern.sound(wav)?;
    let raw = lantern.pcm(hex"00000010000000f0", "s16le", 1, 44100)?;
    if lantern.sound_seconds(clip) == lantern.sound_seconds(raw) {
        print("Same duration");
    }
    return ok(());
}
```

```text
Same duration
```

### `lantern.sound`

Decode a mono or stereo WAV into a reusable sound. Supported encodings include 8-, 16-, 24- and 32-bit PCM, 32-bit float, A-law, μ-law, Microsoft ADPCM and IMA ADPCM. Invalid files or more than 32 MiB of native input fail. The browser editor limits input buffers to 128 KiB.

### `lantern.pcm`

Prepare a sound from complete interleaved sample frames of the given format, channel count and sample rate. For example, `s16le` is signed little-endian 16-bit PCM. Empty data, incomplete frames and non-finite samples return errors.

## Edit a recording

Take the middle half of a bell note. Display its width and duration and export the selection at the original sample rate. One second at 44,100 Hz has 44,100 stereo frames.

```rustv playground
use lantern;
use std sdl;

fn main() -> result<unit> {
    let bell = lantern.note("bell", "G4", 1.0)?;
    let n = lantern.sound_info(bell).frames;
    let middle = lantern.sound_slice(bell, n / 4, n * 3 / 4)?;
    let bars = lantern.waveform(middle, 48)?;
    let wav = lantern.sound_wav(middle)?;
    print(int_text(list_len(bars)) + " bars");
    print(int_text(sdl.load_wav(wav)?.frames) + " frames");
    return ok(());
}
```

```text
48 bars
22050 frames
```

### `lantern.sound_info`

Return the sample rate, number of frames, duration, peak amplitude and root mean square of the unmodified stereo samples. Cache these measurements while drawing.

### `lantern.sound_slice`

Select a nonempty range of sample frames. The starting frame is included and the end frame is excluded. The new sound keeps its playback settings.

### `lantern.waveform`

Return the largest absolute sample across both channels in each column. Choose 1 through 4,096 columns. A shorter recording can reuse the same sample in neighboring columns.

### `lantern.sound_wav`

Encode the original samples as stereo PCM16 WAV bytes. Gain, pan, playback rate and looping affect playback only. See [clip sizes and trimming](../lantern-music.md#trim-a-clip).

## Trigger short sound effects

Enable sound in the player. Press Space or tap the canvas for a tone with a short burst of seeded noise. Escape closes the example. Keep sound effects inside the press branch to avoid retriggering them on every frame.

```rustv playground
use lantern;

fn effects(lantern.Frame page, lantern.Input event, int count) -> result<option<int>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let hit = event.left_pressed || lantern.pressed(event, "Space");
    if hit && event.audio {
        lantern.tone(event, 660.0, 0.15, 0.2)?;
        lantern.noise(event, 0.04, 0.08, 42)?;
    }
    lantern.clear(page, 0x151b35);
    lantern.circle(page, 80.0, 38.0, if hit { 26.0 } else { 20.0 }, 0xffb95b)?;
    lantern.text(page, 40.0, 72.0, 1, "TAP OR SPACE", 0xffeeca)?;
    return ok(some(count));
}

fn main() -> result<unit> {
    let mut window = lantern.window("Tap", 160, 96);
    window.audio = true;
    return lantern.run(window, 0, effects);
}
```

### `lantern.tone`

Queue a fading tone in the current audio-enabled update. Frequency must be 20 through 20,000 Hz, duration zero through two seconds and gain zero through one. Commands in the same frame can overlap.

### `lantern.noise`

Queue a seeded noise burst for up to two seconds with gain between zero and one. A fixed seed makes repeated effects reproducible. Disabled audio, invalid values and stale inputs yield errors.

## Start and stop a looping voice

Turn on sound and click or press Space to toggle a repeating phrase. Keep the voice handle in state so a second action stops the existing loop. Press Escape to exit.

```rustv playground
use lantern;

struct Player(lantern.Sound clip, option<lantern.Voice> voice);

fn update(lantern.Frame page, lantern.Input event, Player player)
        -> result<option<Player>> {
    if lantern.pressed(event, "Escape") { return ok(none()); }
    let mut next = player;
    if event.audio && (event.left_pressed || lantern.pressed(event, "Space")) {
        if let some(current) = player.voice {
            if lantern.playing(current) { lantern.stop(current); }
            next.voice = none();
        } else {
            next.voice = some(lantern.play(event, player.clip)?);
        }
    }
    lantern.clear(page, 0x162039);
    let mut label = "PLAY";
    if let some(voice) = next.voice { label = "STOP"; }
    lantern.text(page, 46.0, 34.0, 2, label, 0x95ebd8)?;
    return ok(some(next));
}

fn main() -> result<unit> {
    let mut window = lantern.window("Loop", 144, 84);
    window.audio = true;
    let mut clip = lantern.melody("bell", "C4 E4 G4 .", 120)?;
    clip.looping = true;
    return lantern.run(window, Player(clip, none()), update);
}
```

### `lantern.play`

Start an independent voice for a prepared sound using the current input. Enable window audio first. Gain must be zero through one, pan −1 through 1 and rate 0.25 through 4. The native engine supports up to 32 simultaneous voices.

### `lantern.playing`

Test whether a particular voice is still active. A completed or stopped voice returns false. Copies refer to the same playback. On the web a one-shot voice that ends exactly at an update boundary is already finished when the next update starts.

### `lantern.stop`

Stop the selected voice, including a looping voice. The sound remains reusable and other voices continue.

## Save a texture and read it back

Run in a scratch directory to create `badge.png`. The example reads back the upper-left pixel and prints the byte length of the encoded PNG. The native file loaders report a failed load by panicking. For recoverable errors use `raster.decode` with a bounded byte read.

```rustv
use lantern;
use std bytes;

fn main() -> result<unit> {
    let badge = lantern.pixel_art(["00", "0."], [0xf7a442])?;
    let data = lantern.texture_encode_png(badge);
    print(int_text(bytes.len(data)));
    lantern.texture_save_png(badge, "badge.png");
    let copy = lantern.texture_load_png("badge.png");
    print(int_text(lantern.texture_pixel(copy, 0, 0)));
    return ok(());
}
```

### `lantern.texture_encode_png`

Encode a texture to PNG bytes with 8-bit RGB or RGBA channels. Stored DEFLATE blocks make the output close to the raw pixel size.

### `lantern.texture_save_png`

Write a PNG through a temporary file beside the target and rename it after writing. Create the destination directory first. File errors can panic.

### `lantern.texture_load_png`

Load a single PNG from a text path into an immutable image. The native decoder handles interlacing and transparency and keeps the high byte of 16-bit samples. Missing or malformed files can panic.

### `lantern.texture_pixel`

Return an unsigned `0xRRGGBBAA` value for the selected column and row. Check `image_width` and `image_height` first because invalid coordinates can panic.

## Load a PPM texture

Save the three lines `P3`, `1 1`, and `255 255 0 0` in `red.ppm`. The result is a one-pixel red image with opaque alpha.

```rustv
use lantern;

fn main() {
    let red = lantern.texture_load_ppm("red.ppm");
    if lantern.texture_pixel(red, 0, 0) == 0xff0000ff { print("Red"); }
}
```

### `lantern.texture_load_ppm`

Read an 8-bit P3 or P6 portable pixmap from a native file path. Missing files, malformed input or unsupported formats can panic.

## Construct a colored triangle

Create three vertices directly, then associate a separate RGBA record with the face. Each vertex and color channel can be inspected by name. This example uses the native core SDK.

```rustv
use lantern;

fn main() {
    let face = lantern.Triangle(lantern.Vec3(0.0, 0.0, 0.0),
                                lantern.Vec3(1.0, 0.0, 0.0),
                                lantern.Vec3(0.0, 1.0, 0.0));
    let tint = lantern.VertexColor(0.2, 0.6, 1.0, 0.8);
    print(f32_text(face.b.x));
    print(f32_text(tint.a));
}
```

### `lantern.Triangle`

Construct a triangle from three `lantern.Vec3` points in winding order. The positions remain accessible as `a`, `b` and `c`.

### `lantern.VertexColor`

Construct a four-channel floating-point color record with fields `r`, `g`, `b` and `a`. Use normalized values from zero through one for model colors.

## Select connected triangles

The first two faces share an edge and form a square. The last triangle stands alone. Select face `1` twice and include an out-of-range face. Only face `1` survives. Its first vertex is `2`. Expanding the selection to connected faces finds both halves of the square and four distinct vertices.

```rustv playground
use lantern;

fn main() {
    let first = lantern.MeshTriangle(0, 1, 2);
    let indices = [first.a, first.b, first.c, 2, 3, 0, 4, 5, 6];
    let count = lantern.mesh_triangle_count(7, list_len(indices));
    let selected = lantern.mesh_selection(count, [1, 1, 9]);
    for seed in selected {
        if let some(face) = lantern.mesh_triangle(7, indices, seed) {
            print(int_text(face.a));
        }
        let faces = lantern.mesh_island(7, indices, seed);
        let points = lantern.mesh_vertices(7, indices, faces);
        print(int_text(list_len(faces)));
        print(int_text(list_len(points)));
    }
}
```

```text
2
2
4
```

### `lantern.MeshTriangle`

Group three vertex indices in winding order. A set compares indices in the order `a`, `b`, `c`, so reversing the winding gives a distinct key when the indices differ. These are positions in a vertex buffer. Use `lantern.Triangle` when you have three spatial points instead.

### `lantern.mesh_triangle_count`

Count complete triples of indices. Pass the number of indices as the second argument. If it is zero, each group of three consecutive vertices forms a face. A trailing one or two entries are ignored. This count does not check individual indices.

### `lantern.mesh_selection`

Keep each zero-based face number below `count` once, in ascending order. Here `[1, 1, 9]` becomes `[1]` because the mesh has three faces.

### `lantern.mesh_triangle`

Read one face as three vertex indices. If the face is missing or any index lies outside the vertex buffer, the result is `none()`. With an empty index list, face `1` uses vertices `3`, `4` and `5`.

### `lantern.mesh_island`

Find the seed face and all faces connected to it through shared vertices. A single shared vertex is enough. The result is sorted by face number. Invalid faces are skipped and an invalid seed gives an empty list. In an unindexed mesh each valid face is its own island.

### `lantern.mesh_vertices`

Collect the distinct vertex indices of the selected faces in ascending order, skipping invalid faces. Apply a translation once per index to avoid moving a shared corner twice.

## Pick a visible triangle

Convert a pointer position into a sample once per click. Test each face
with the original four clip coordinates from its projection. Keep the
smallest depth. Here the vertices lie at different distances, so the
first vertex contributes half of the interpolated texture color.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let size = lantern.Vec2(640.0, 360.0);
    let center = lantern.Vec2(320.0, 180.0);
    let some(p) = lantern.screen_pick(center, size) else { return err("outside"); };
    if p != lantern.ScreenPick(0.0f64, 0.0f64) { return err("off center"); }
    let a = lantern.ClipPoint(-1.0, -1.0, -1.0, 1.0);
    let b = lantern.ClipPoint(2.0, -2.0, 0.0, 2.0);
    let c = lantern.ClipPoint(0.0, 4.0, 4.0, 4.0);
    let wanted = lantern.ProjectedTriangleHit(0.25, lantern.Vec3(0.5, 0.25, 0.25));
    if let some(hit) = lantern.projected_triangle(p, a, b, c) {
        if hit == wanted { print("center hit"); }
    }
    return ok(());
}
```

```text
center hit
```

### `lantern.ClipPoint`

Store a vertex's homogeneous `x`, `y`, `z`, and `w` before dividing by
`w`. A vertex can lie behind the camera when part of its face is visible.

### `lantern.ScreenPick`

The normalized sample produced by `lantern.screen_pick`. Reuse it for
each triangle in the viewport.

### `lantern.ProjectedTriangleHit`

The sampled depth and three perspective-correct weights in vertex order.
Use those weights to interpolate UVs, positions or vertex colors.

### `lantern.screen_pick`

Supply a viewport-local point and the viewport size, both in pixels.
The origin is the top left. For pixel indices, add half a pixel to both
coordinates. A nonpositive extent, nonfinite coordinate or point outside
the half-open viewport produces `none()`.

### `lantern.projected_triangle`

Test both face orientations and include shared edges. The result is
`none()` for a miss, invalid geometry or a sample outside the clip
volume. A depth of −1 is on the near plane, and 1 is on the far plane.

## Inspect a GLB mesh

Use a valid binary glTF file named `scene.glb` containing a first mesh and primitive. Check the vertex and index counts before reading the first position and face. Access uses zero-based indices. Invalid files or out-of-bounds model access can panic.

```rustv
use lantern;

fn main() {
    let model = lantern.model_load_glb("scene.glb");
    if position_count(model, 0, 0) > 0 {
        let vertex = lantern.model_position(model, 0, 0, 0);
        let tint = lantern.model_color(model, 0, 0, 0);
        print(f32_text(vertex.x));
        print(f32_text(tint.a));
        if has_base_image(model, 0, 0) {
            let image = lantern.model_base_texture(model, 0, 0);
            let channel = base_uv_set(model, 0, 0);
            let uv = lantern.model_uv(model, 0, 0, 0, channel);
            print(int_text(image_width(image)));
            print(f32_text(uv.x));
        }
    }
    if index_count(model, 0, 0) >= 3 {
        let face = lantern.model_triangle(model, 0, 0, 0);
        print(f32_text(face.a.z));
    }
}
```

### `lantern.model_load_glb`

Load a native binary glTF 2.0 model with embedded geometry. The importer expects dense floating-point position vectors. Invalid input can panic.

### `lantern.model_position`

Read one vertex position as a three-dimensional vector. Validate mesh, primitive and vertex indices against the asset before accessing.

### `lantern.model_triangle`

Resolve the three positions of a triangle in source winding order. Unindexed geometry uses consecutive vertices. A triangle needs three entries starting at three times its index.

### `lantern.model_uv`

Read a vertex’s UV coordinate from texture-coordinate set zero or one. A missing set defaults to zero. Use `base_uv_set` to select the material’s coordinates.

### `lantern.model_color`

Return the RGBA vertex color from floating-point or normalized integer channels. A missing color attribute defaults to opaque white.

### `lantern.model_base_texture`

Decode the embedded PNG assigned to the primitive’s base-color material slot. Check `has_base_image` before loading it.

## Turn a sprite about its center

Point the same arrow right, diagonally down and down. Prepare a sprite once for the quarter turn and draw the diagonal directly. See [Air Mail](../index.html#play/mail) for a working flight path.

```rustv playground
use lantern;
use std sdl;

fn main() -> result<unit> {
    let arrow = lantern.pixel_art([".......", "....0..", ".00000.", "....0..", "......."], [0xffba54])?;
    let wing = lantern.sprite(sdl.resize(arrow, 35, 25, "nearest")?);
    let down = lantern.rotate_sprite(wing, 90.0, "nearest")?;
    let page = lantern.frame(120, 48)?;
    lantern.clear(page, 0x132849);
    lantern.draw_centered(page, wing, lantern.Vec2(20.0, 24.0))?;
    lantern.draw_rotated(page, wing, lantern.Vec2(60.0, 24.0), 45.0, "linear")?;
    lantern.draw_centered(page, down, lantern.Vec2(100.0, 24.0))?;
    print(f32_text(lantern.sprite_size(down).x));
    return ok(());
}
```

```text
25.0
```

### `lantern.rotate_sprite`

Return a new sprite turned clockwise by a finite number of degrees. Right angles preserve pixels. Use `"nearest"` for pixel art or `"linear"` for interpolation. Save frequently used angles to reuse them across frames.

### `lantern.draw_rotated`

Turn a sprite and draw it at the requested center in a single call. Pass the original sprite each frame. A negative angle turns counterclockwise. The same [image limits](../sdl.md#rotate-an-image) apply to both helpers.

## Shape a sign and a pennant with one sprite

Draw the complete image on a slanted sign, then take a triangular section of the same art for a pennant. Move the peak horizontally to change its angle.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let art = lantern.pixel_art(["01110", "11211", "12221", "11211", "01110"],
                                [0xe34841, 0xffbc58, 0xfff7db])?;
    let sign = lantern.sprite(art);
    let page = lantern.frame(144, 80)?;
    lantern.clear(page, 0x153956);
    lantern.draw_quad(page, sign, lantern.Vec2(12.0, 18.0), lantern.Vec2(78.0, 8.0),
                       lantern.Vec2(68.0, 72.0), lantern.Vec2(19.0, 64.0))?;
    let peak = lantern.vertex(108.0, 11.0, 0.5, 0.0);
    let left = lantern.vertex(81.0, 65.0, 0.0, 1.0);
    let right = lantern.vertex(136.0, 65.0, 1.0, 1.0);
    lantern.draw_mesh(page, sign, [peak, left, right], [0, 1, 2])?;
    print(int_text(lantern.width(page)));
    return ok(());
}
```

```text
144
```

### `lantern.vertex`

Associate a pixel position with a point on the sprite. Use `(0.0, 0.0)` for the top left of the texture and `(1.0, 1.0)` for the bottom right. This returns an untinted `sdl.Vertex`. For colored light or transparency, create one with `sdl.vertex`.

### `lantern.draw_mesh`

Draw indexed triangles using a sprite. Each group of three zero-based indices names the three corners of a face. Reuse indices along a seam so moving one vertex moves both faces. See [Sky Carp](../index.html#play/carp) for an animated mesh.

### `lantern.draw_quad`

Stretch a sprite across four corners in top left, top right, bottom right and bottom left order. Two triangles share the diagonal between the first and third corners. Straight alpha preserves translucent edges.

## Tint the tiles of a sprite sheet

Make one sprite with two shapes. Reuse a rectangle on the left and ask for the second cell directly on the right. The small copy at the bottom shows the entire original sheet.

```rustv playground
use lantern;
use std sdl;

fn main() -> result<unit> {
    let art = lantern.pixel_art([".0.0.0", "000.0.", ".0.0.0"], [0xffffff])?;
    let sheet = lantern.sprite(art);
    let page = lantern.frame(100, 66)?;
    lantern.clear(page, 0x282041);
    let cross = lantern.cell(sheet, 2, 1, 0)?;
    lantern.draw_region(page, sheet, cross, sdl.rect(11.0, 7.0, 33, 33), 0x6be5daff, "blend")?;
    lantern.draw_cell(page, sheet, 2, 1, 1, sdl.rect(56.0, 7.0, 33, 33), 0xffba64ff, "add")?;
    lantern.draw_tinted(page, sheet, sdl.rect(38.0, 48.0, 24, 12), 0xf487b5ff, "blend")?;
    print(int_text(cross.width));
    return ok(());
}
```

```text
3
```

### `lantern.cell`

Find the source box for one cell of an evenly divided sheet. Index zero is at the top left. Continue across each row before moving to the next. Use up to 4,096 cells.

### `lantern.draw_cell`

Draw a grid cell at the size of the target rectangle without splitting the other sprites into separate images.

### `lantern.draw_region`

Draw any crop that fits the sprite. Positions round to whole pixels, with ties away from zero. The target clips against the frame. The [blend modes](../sdl.md#paint-a-surface) determine how the tint and background combine.

### `lantern.draw_tinted`

Draw a whole sprite scaled to the target. Use a tint in `0xRRGGBBAA` order. White keeps the source colors, and the last byte controls opacity for `"blend"`.

## Move along a route

Draw the straight return path first, then follow the curved path. Change `0.75` to place the marker closer to either endpoint.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let page = lantern.frame(172, 88)?;
    lantern.clear(page, 0x152241);
    let a = lantern.Vec2(10.0, 66.0);
    let b = lantern.Vec2(162.0, 66.0);
    let back = lantern.route([b, a])?;
    let arc = lantern.bezier(a, lantern.Vec2(48.0, 0.0),
                             lantern.Vec2(124.0, 0.0), b, 32)?;
    let track = lantern.Route(arc.points, arc.stops, arc.length);
    lantern.draw_path(page, back, 0x759dbb)?;
    lantern.draw_path(page, track, 0xece3cb)?;
    let mark = lantern.follow(track, 0.75)?;
    lantern.rect(page, mark.x - 4.0, mark.y - 4.0, 9, 9, 0xff835f)?;
    return ok(());
}
```

### `lantern.Route`

Hold points, a cumulative distance for each point and the total distance in pixels. The constructor trusts the supplied distances. Rebuild with `lantern.route` after editing the points.

### `lantern.route`

Measure the straight segments between 2 to 1,025 points. The first stop is zero. Repeating a point adds a zero-length segment. Each coordinate must be finite and within ±16,384 pixels.

### `lantern.bezier`

Approximate a cubic Bézier curve with 1 to 1,024 straight segments. Pass the starting point, two control points, the ending point and the number of segments. More segments follow tight bends more closely.

### `lantern.follow`

Find the position at a fraction of the measured distance. Finite values outside 0 to 1 stop at the nearest endpoint. A path of length zero always returns its first point.

### `lantern.draw_path`

Join consecutive points with straight lines in the given RGB color. To close the outline, repeat its first point at the end.

## Follow and pick a spline

Use [Catmull–Rom interpolation](https://www.cemyuksel.com/research/catmullrom_param/) for a path through waypoints. Sample the resulting line by pixel distance. The orange marker below is the closest point to the cross, with a short line showing the direction of travel.

```rustv playground
use lantern;

fn main() -> result<unit> {
    let page = lantern.frame(208,116)?;
    lantern.clear(page,0x202e49);
    let looped = lantern.catmull_rom([lantern.Vec2(20.0,56.0),lantern.Vec2(72.0,18.0),
        lantern.Vec2(187.0,42.0),lantern.Vec2(144.0,96.0),lantern.Vec2(48.0,86.0)],16,true)?;
    lantern.draw_path(page,looped,0xffe8bd)?;
    let hit = lantern.nearest_route(looped,lantern.Vec2(125.0,48.0))?;
    let dot = lantern.sample_route(looped,hit.distance+36.0,true)?;
    let start = lantern.RouteSample(hit.point,hit.tangent,hit.segment,hit.distance);
    let p = start.point;
    let tip = lantern.add(p,lantern.scale(start.tangent,18.0));
    lantern.line(page,120.0,48.0,130.0,48.0,0x93a9c9)?;
    lantern.line(page,125.0,43.0,125.0,53.0,0x93a9c9)?;
    lantern.line(page,p.x,p.y,tip.x,tip.y,0xff845e)?;
    lantern.rect(page,p.x-3.0,p.y-3.0,7,7,0xff845e)?;
    lantern.rect(page,dot.point.x-3.0,dot.point.y-3.0,7,7,0x71e1c2)?;
    ok(())
}
```

### `lantern.RouteSample`

A point on the path, its direction of travel, the zero-based segment and the distance in pixels from the start. The direction has unit length except on a stationary path, where it is zero. Use `point` to place a sprite and `tangent` to aim it.

### `lantern.catmull_rom`

Build an open or closed centripetal spline. Supply 2 to 1,025 positions and 1 to 1,024 steps per span. Consecutive duplicates collapse. A closed path needs at least three remaining waypoints and returns to its start. An open path with a single remaining position stands still. The result can contain up to 1,024 straight segments. Both the waypoints and all sampled positions must fit the coordinate limits of [`lantern.route`](#move-along-a-route).

### `lantern.sample_route`

Sample a measured route at a finite distance. Set `wrap` to loop in either direction. Otherwise distances clamp at both ends. At an interior stop, take the outgoing nonempty segment. At the final stop, take the incoming segment. Interior samples use binary search on the cumulative distances. Construct the route once and rebuild it after edits.

### `lantern.nearest_route`

Find the closest point to a position within the same coordinate limits. This scans every segment and rejects stale cumulative distances. At a crossing with equal distances, the earliest point along the route wins. At a shared endpoint the tangent follows the same convention as `lantern.sample_route`. On a very long path two nearby distances can round to the same `f32`. Use the returned point directly for precise placement.

## Draw a packed icon

Choose a palette with a transparent entry at zero. Each byte in this eight-row diamond encodes one full line. Draw it in two colors with a different second ink.

```rustv playground
use lantern;
use std sdl;

fn main() -> result<unit> {
    let chip = hex"183c7effff7e3c18";
    let layout = sdl.index_spec(1, "msb")?;
    let warm = lantern.indexed_sprite(chip, 8, 8, layout, [0, 0xff702aff])?;
    let cool = lantern.indexed_sprite(chip, 8, 8, layout, [0, 0x1af2aaff])?;
    let page = lantern.frame(96, 48)?;
    lantern.clear(page, 0x202139);
    lantern.blit(page, warm, 8.0, 8.0, 32, 32)?;
    lantern.blit(page, cool, 56.0, 8.0, 32, 32)?;
    print(f32_text(lantern.sprite_size(warm).x));
    return ok(());
}
```

```text
8.0
```

### `lantern.indexed_sprite`

Load one [packed tile](../sdl.md#pack-a-sprite-into-a-few-bytes) directly into a sprite. Set the dimensions, index depth, bit order and palette to match the source. Each used index needs a color, including transparent pixels. Store the resulting variants in game state to reuse them across frames.

## Compare two images

Drag the divider to reveal more or less of the enlarged tile. Focus the window and try Left, Right, Home and End. The [Loupe Studio editor](../learning.md#edit-a-sprite-in-loupe-studio) uses this technique to compare two different ways to enlarge a drawing.

```rustv playground
use lantern as art;
use std layout as l;
use std ui;
use std math;

fn main() -> result<unit> {
    let bounds = l.Rect(12,12,144,96);
    let camera = ui.fit_canvas(bounds,l.Size(6,4))?;
    let seed = art.pixel_art(["..00..",".0110.","011110","..22.."],
        [0x47ba97,0x97faca,0xffb351])?;
    let stamp = art.sprite(art.canvas_tile(camera,seed,bounds)?);
    let start = ui.split(bounds,true,8,0,0,68)?;
    art.run(art.window("Reveal",168,120),start,|p,e,old| {
        if art.pressed(e,"Escape") && !ui.split_parts(old).dragging { return ok(none()); }
        let next = ui.split_step(old,art.ui_event(e));
        let sides = ui.split_parts(next);
        art.clear(p,0x192d40);
        art.blit_clip(p,stamp,12,12,sides.first)?;
        let d = sides.divider;
        art.rect(p,math.from_int(d.x),12.0,8,96,0xffe3a5)?;
        ok(some(next))
    })
}
```

### `lantern.ui_event`

Translate the pointer, click position, key repeats, modifiers and committed text from a Lantern input frame into one `ui.Event`. A lost focus produces Escape so an active drag rolls back. Wheel motion stays on the input frame.

### `lantern.canvas_tile`

Sample a rectangular part of a [canvas](ui.md#pan-and-zoom-a-canvas) with nearest neighbors. Use a source image matching the canvas dimensions and a nonempty screen rectangle wholly inside the visible image. A crop can contain up to 1,048,576 pixels with neither side over 16,384. For an interpreted playground example, keep the crop within its 16,384-item collection limit. Keep the sprite until the source or its projection changes.

### `lantern.blit_clip`

Draw a sprite at integer screen coordinates and clip to a screen rectangle and the frame. Transparent colors use the same rounding as `draw_region` with white tint and `blend`. Empty intersections leave the frame unchanged. Rectangles with overflowing edges return an error.
