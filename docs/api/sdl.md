# Transform pixels, audio and byte buffers

The [RustV-SDL guide](../sdl.md) explains how these portable operations relate to the engine. They can also run in a program with no window or audio device. Pixel values are packed in `0xRRGGBBAA` order.

## Split an axis and label a button

Set `raw` to `32767i64` to switch from braking to accelerating. Try `"switchpro"` to change the label on the same physical button.

```rustv playground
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

### `sdl.gamepad_label`

Get the label printed at a face position on a controller model. Pass `South`, `East`, `West` or `North`. See [controller layouts](../sdl.md#map-a-controller) for model names.

### `sdl.gamepad_value`

Convert one signed raw sample into a button or axis value using SDL's polling rules. Use 0 or 1 for a button, −32768 through 32767 for an axis, or 0 through 15 for a hat. The sign in `-a2` selects the negative half of axis 2. Invalid names, elements or samples return errors. The calculation needs no connected device.

## Reduce a sprite to a palette

Select the closest available color, then quantize the complete tile. Include transparent black in the palette to keep the empty pixel. Mirror the tile and enlarge it with nearest-neighbor sampling for sharp edges.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let palette = [0, 0x223355ff, 0xff8844ff];
    let tile = image_from_pixels(2, 1, [0xff8020ff, 0])?;
    print(int_text(sdl.closest(palette, 0xff8020ff)?));
    let indexed = sdl.quantize(tile, palette)?;
    let facing_left = sdl.flip(indexed, true, false)?;
    let big = sdl.resize(facing_left, 16, 8, "nearest")?;
    print(int_text(image_width(big)));
    return ok(());
}
```

```text
2
16
```

### `sdl.closest`

Return the zero-based index of the closest RGBA color in a palette of 1 through 256 entries. The first entry wins a tie. Invalid color values or palette sizes fail.

### `sdl.quantize`

Replace every pixel with its nearest RGBA palette entry. Alpha participates in the comparison and can change. Supply at least one and at most 256 colors.

### `sdl.flip`

Reflect a copy horizontally, vertically or on both axes according to the two flags. The input and its dimensions are preserved.

### `sdl.resize`

Scale an image to an exact width and height with `nearest` or `linear` sampling. Invalid sizes and other filters fail. The playground accepts images up to 512 by 512.

## Convert packed pixel layouts

Pack opaque red into a 16-bit RGB565 pixel, then decode it. Full red is exactly representable and the packed number is `0xf800`. Intermediate colors can lose precision.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let red = 0xff0000ff;
    let pixel = sdl.pack("rgb565", red)?;
    if pixel == 0xf800 { print("RGB565 red"); }
    if sdl.unpack("rgb565", pixel)? == red { print("Round trip"); }
    return ok(());
}
```

```text
RGB565 red
Round trip
```

### `sdl.pack`

Convert a 32-bit RGBA value into a named packed format such as `rgb565` or `argb8888`. A format without alpha drops it. See [packed layouts](../sdl.md#convert-raw-pixels) for channel order. Unknown formats and values above 32 bits fail.

### `sdl.unpack`

Decode a pixel into `0xRRGGBBAA` using the same format as the encoder. The pixel must fit the format’s bit width. Formats without alpha produce opaque colors.

## Transfer a strip of pixels

Convert three RGB pixels to RGBA, then read back the red channel of the last pixel. The first two lines give the source and destination sizes in bytes.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let src = sdl.pixel_spec("rgb24", "srgb")?;
    let dest = sdl.pixel_spec("rgba32", "srgb")?;
    let row = sdl.surface(3, 1, 0xe74b28ff)?;
    let data = sdl.encode_pixels(row, src)?;
    let copy = sdl.convert_pixels(data, 3, 1, src, dest)?;
    let strip = sdl.decode_pixels(copy, 3, 1, dest)?;
    print(int_text(sdl.pixel_bytes(3, 1, src)?));
    print(int_text(sdl.pixel_bytes(3, 1, dest)?));
    print(int_text(image_pixel(strip, 2, 0) >> 24));
    return ok(());
}
```

```text
9
12
231
```

Switch the destination to `"rgb565"`. Each pixel now fits in two bytes, so the row takes six. The last line still reads `231`. Now change the source color from `0xe74b28ff` to `0xe64b28ff`. With only five bits for red, 230 and 231 both decode to 231. Switch back to `"rgba32"` to recover 230.

### `sdl.pixel_spec`

Describe the order of the channels and how to interpret their brightness. Choose an [RGB layout](../sdl.md#convert-raw-pixels) and one of `"srgb"`, `"linear"` or `"hdr10"`. For a [video frame](../sdl.md#send-a-video-frame) use a matching format and matrix, such as `sdl.pixel_spec("nv12", "bt709")?`.

### `sdl.pixel_bytes`

Get the exact number of bytes in a tightly packed image. For video, the size includes every plane and a full color pair for the last partial block at an odd width or height.

### `sdl.encode_pixels`

Write an sRGB image as raw bytes in the requested format and space. A destination without alpha discards opacity.

### `sdl.convert_pixels`

Convert rows directly from one pixel specification to another. Dimensions stay the same. The input length must match `sdl.pixel_bytes` for the source exactly.

### `sdl.decode_pixels`

Read a raw buffer into a fresh 8-bit sRGB image. The first pixel is at the top left. A source without alpha gives opaque pixels.

## Patch a row

The last byte of each incoming row is padding. Keep the first pixel and replace the second one with gold.

```rustv playground
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let rgb = sdl.pixel_spec("rgb24", "srgb")?;
    let row = sdl.pack_rows(hex"102030445566ee", 2, 1, 7, rgb)?;
    let end = sdl.rect(1.0, 0.0, 1, 1);
    let next = sdl.update_pixels(row, 2, 1, rgb, end, hex"ffc344", 0)?;
    print(int_text(sdl.pixel_pitch(2, rgb)?));
    print(encoding.hex(row));
    print(encoding.hex(next));
    return ok(());
}
```

```text
6
102030445566
102030ffc344
```

Try moving the rectangle to the left edge. The first three bytes now change.

### `sdl.pixel_pitch`

Find the minimum distance in bytes between rows. For planar images this is the pitch of the first plane.

### `sdl.pack_rows`

Copy active pixels to a tightly packed buffer. Use zero for the pitch if the input is already tight. The last row can end after the visible pixels. See [padded rows and video planes](../sdl.md#read-padded-rows).

### `sdl.update_pixels`

Replace a rectangle in a tightly packed image. Both inputs keep their original bytes. The patch has its own pitch and uses the same pixel format as the base. Choose a whole-pixel rectangle that fits inside the image. [Video tiles](../sdl.md#update-a-video-tile) can share color samples with their neighbors.

## Convert color channels and brightness

Apply the sRGB transfer function to a single channel and use PQ for a separate brightness measurement in nits. These operations use single precision, so allow for roundoff when converting back.

```rustv playground
use std sdl;

fn main() {
    let linear = sdl.srgb_to_linear(0.5);
    print(f32_text(linear));
    print(f32_text(sdl.srgb_from_linear(linear)));
    let signal = sdl.pq_from_nits(100.0);
    print(f32_text(sdl.pq_to_nits(signal)));
}
```

```text
0.21404114365577698
0.5
99.99971771240234
```

### `sdl.srgb_to_linear`

Decode a normalized sRGB channel into linear light. Use linear channels for computations such as light mixing.

### `sdl.srgb_from_linear`

Encode a linear-light channel with the sRGB transfer curve for display.

### `sdl.pq_from_nits`

Convert brightness in nits to a normalized perceptual quantizer signal. Input is clamped to the range from zero through 10,000 nits.

### `sdl.pq_to_nits`

Decode a normalized PQ signal to brightness in nits. Full-scale input corresponds to 10,000 nits.

## Replay a sequence of die rolls

Save the returned state after each draw. A starting state of 42 and a limit of six produce the one-based rolls 1, 5 and 1.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let mut state = 42;
    for i in 0..3 {
        let draw = sdl.roll(state, 6)?;
        print(int_text(draw.value + 1));
        state = draw.state;
    }
    return ok(());
}
```

```text
1
5
1
```

### `sdl.roll`

Draw a reproducible integer in the half-open range from zero to `limit` and return `value` with the next `state`. Zero is a valid seed. A limit outside 1 through 2,147,483,647 is an error.

## Check byte buffers

Feed a CRC back into the next call to process a file in pieces. The example compares the incremental and complete CRC-32 values. Murmur3 takes its seed after the data.

```rustv playground
use std sdl;

fn main() {
    let prefix = sdl.crc32(0, b"Rus");
    if sdl.crc32(prefix, b"tV") == sdl.crc32(0, b"RustV") {
        print("Same checksum");
    }
    print(int_text(sdl.crc16(0, b"RustV")));
    print(int_text(sdl.murmur3(b"RustV", 0)));
}
```

```text
Same checksum
9717
3374009901
```

### `sdl.crc16`

Compute a 16-bit cyclic redundancy check for the bytes. Start with zero or continue from a previous CRC-16.

### `sdl.crc32`

Compute a 32-bit cyclic redundancy check. Passing the preceding CRC-32 as the seed allows incremental processing.

### `sdl.murmur3`

Compute a seeded Murmur3 hash of one byte buffer. Use a fixed seed to compare repeatable test results.

## Pack a game checkpoint

Write the level and offset into a small record, keep its bytes and read it through a fresh cursor. Each exact read checks that the entire value is present. Try removing the last byte.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let save = sdl.writer();
    sdl.write_bytes(save, b"RV")?;
    sdl.write_uint(save, "u16le", 300)?;
    sdl.write_int(save, "i8", -4i64)?;
    print(int_text(sdl.stream_size(save)) + " bytes");

    let load = sdl.memory(sdl.contents(save), "read")?;
    if sdl.read_exact(load, 2)? != b"RV" { return err("Wrong file"); }
    print(int_text(sdl.read_uint(load, "u16le")?));
    print(i64_text(sdl.read_int(load, "i8")?));
    sdl.seek(load, -1i64, "end")?;
    print("Byte " + int_text(sdl.tell(load)));
    if sdl.read_bytes(load, 8) != hex"fc" { return err("Extra bytes"); }
    return ok(());
}
```

```text
5 bytes
300
-4
Byte 4
```

### `sdl.writer`

Start an empty, growable `sdl.Stream`. Add data and take a snapshot with `sdl.contents`. Use [Save a checkpoint](../sdl.md#give-a-game-a-save-file) to try a complete file.

### `sdl.memory`

Open a copy of the supplied bytes at position zero. Choose `"read"` for read-only, `"fixed"` to overwrite existing bytes or `"grow"` to allow extending the file.

### `sdl.stream_size`

Return the length in bytes. Seeking or overwriting a byte keeps the same length.

### `sdl.tell`

Read the zero-based position of the next byte. At the end this equals `sdl.stream_size(file)`.

### `sdl.seek`

Move by a signed byte offset from `"start"`, `"current"` or `"end"`. The returned position lies between zero and the stream length. To append, seek by `0i64` from `"end"`.

### `sdl.contents`

Take a snapshot of the entire file. The cursor stays in place. Pass the result to `write_bytes` to save it or `sdl.memory` to get a second cursor.

### `sdl.read_bytes`

Consume up to the requested number of bytes. A positive request at the end returns an empty buffer.

### `sdl.read_exact`

Consume exactly the requested number of bytes or return an error without moving the cursor.

### `sdl.write_bytes`

Write bytes from the current position. Check the returned count on a fixed stream, where a partial write leaves the cursor at the end. Read-only streams return an error.

### `sdl.read_uint`

Read an unsigned integer. Use `u8` or a width and byte order such as `u16le`, `u32be` or `u64le`. An incomplete word leaves the cursor unchanged.

### `sdl.write_uint`

Write an unsigned value with a [specified byte order](../sdl.md#choose-the-byte-order). A value too large for the format or for the remaining fixed space returns an error before writing.

### `sdl.read_int`

Read a signed, two’s complement word and sign-extend it to `i64`. Use `i8` or a width and byte order such as `i16be`, `i32le` or `i64be`.

### `sdl.write_int`

Write an `i64` in a signed format. For example, `-4i64` fits in `"i8"` and produces `fc`. Values outside the chosen signed range leave the file unchanged.

## Save and inspect a WAV

Convert four raw samples into a complete WAV recording. Load it back to check the source bit depth and the decoded number of frames.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let spec = sdl.audio_spec("u8", 1, 8000)?;
    let file = sdl.save_wav(hex"80c08040", spec)?;
    let clip = sdl.load_wav(file)?;
    print(int_text(clip.bits) + " bits");
    print(int_text(clip.frames) + " frames");
    return ok(());
}
```

```text
8 bits
4 frames
```

### `sdl.load_wav`

Read a WAV file into an `sdl.Wave`. Decode PCM, IEEE float, A-law, μ-law, Microsoft ADPCM or IMA ADPCM. Use `wave.spec` when converting or playing the returned samples. The [WAV guide](../sdl.md#read-and-write-a-wav-recording) explains frame boundaries and supported sizes.

### `sdl.save_wav`

Write complete interleaved sample frames into a WAV byte buffer. The file uses little-endian PCM or IEEE float at the requested sample rate. Channels keep SDL’s default speaker order.

## Convert an audio clip

Describe the input and output layouts, convert the whole buffer and count the resulting frames. Doubling the sample rate turns eight mono frames into sixteen stereo frames. For WAV files first decode the container with [WAV tools](wav.md).

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let input = sdl.audio_spec("u8", 1, 22050)?;
    let output = sdl.audio_spec("f32le", 2, 44100)?;
    let audio = sdl.convert_audio(hex"004080c0ff808080", input, output)?;
    print(int_text(sdl.audio_frames(audio, output)?));
    return ok(());
}
```

```text
16
```

### `sdl.audio_spec`

Validate a raw audio layout and return its `format`, `channels` and `rate`. Use 1 through 8 channels at 8,000 through 192,000 Hz. Formats are `u8`, `s8`, `s16le`, `s16be`, `s32le`, `s32be`, `f32le` and `f32be`.

### `sdl.convert_audio`

Convert a complete interleaved clip between sample types, channel counts and rates. Partial frames and oversized buffers fail. Input and output each have a limit of 32 MiB on desktop, 8 MiB in compiled web games and 128 KiB in the playground.

### `sdl.audio_frames`

Count complete interleaved frames using the specified format and channel count. A trailing partial frame or invalid specification is an error.

## Convert a recording as it arrives

Use a shared converter to keep the filter’s position between blocks. This example feeds it a stereo track in two pieces and routes only the right channel to the left speaker. The silent channel uses the middle value of unsigned 8-bit audio.

```rustv playground
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let input = sdl.audio_spec("u8", 2, 22050)?;
    let output = sdl.audio_spec("s16le", 2, 44100)?;
    let stream = sdl.audio_stream(input, output)?;
    let pair = sdl.remap_audio(hex"4080ff00", input, [1i64, -1i64])?;
    print(encoding.hex(pair));
    let start = sdl.push_audio(stream, pair)?;
    let middle = sdl.push_audio(stream, hex"808080808080808080808080")?;
    let end = sdl.finish_audio(stream)?;
    print(int_text(sdl.audio_frames(start, output)?));
    print(int_text(sdl.audio_frames(middle, output)?));
    print(int_text(sdl.audio_frames(end, output)?));
    return ok(());
}
```

```text
80800080
0
2
14
```

### `sdl.audio_stream`

Start a converter for one input and output layout. Copies share a position. To convert two different songs at once, give each its own converter. [Try the ferry horn](../index.html#play/harbor).

### `sdl.push_audio`

Supply complete interleaved frames in order. Collect the returned bytes on every call. A rate change can leave the first output empty while the filter waits for more input. Invalid data or an oversized result leaves the stream unchanged.

### `sdl.finish_audio`

Return all remaining output and reset the stream for reuse. After finishing, a second call returns empty bytes. Concatenating the successful outputs in order gives the same recording as `sdl.convert_audio`.

### `sdl.remap_audio`

Choose a source for each output channel. Use a list of signed indices such as `[1i64, 0i64]` for a stereo swap. Repeat an index to duplicate a channel or use `-1i64` to silence it. The output keeps the input layout and rate.

## Mix two buffers

Use raw samples of the same format, channel count and sample rate. Here the base is unsigned 8-bit silence and the second buffer supplies four samples at half gain. Print the mixed bytes as hexadecimal.

```rustv playground
use std encoding;
use std sdl;

fn main() -> result<unit> {
    let samples = sdl.mix(hex"80808080", hex"4080c080", "u8", 0.5)?;
    print(encoding.hex(samples));
    return ok(());
}
```

```text
6080a080
```

### `sdl.mix`

Add the source samples to a copy of the base at a gain from zero through one. Both buffers must have the same byte length and contain whole samples in the named format. Invalid gain, format or layout returns an error.

## Rotate image pixels

A clockwise quarter turn converts a three-pixel row into a column with the leftmost color at the top.

```rustv playground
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

### `sdl.rotate`

Turn an image about its center by a finite angle in degrees. Pass `"nearest"` for hard edges or `"linear"` for interpolation between four neighboring pixels. Right angles keep all pixels intact. At other angles the new bounds surround the rotated pixel centers. Leave a transparent border for smooth sampling. See [rotating an image](../sdl.md#rotate-an-image) for size limits.

## Draw a corner once

The line turns at a pixel shared by two segments. It gets one coat of half-opacity red. Add a little green and inspect the red channel in both images.

```rustv playground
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

### `sdl.surface`

Create a solid image with positive pixel dimensions. Supply a color in `0xRRGGBBAA` form. Zero gives a fully transparent background.

### `sdl.point`

Build a pixel position. Each coordinate is a finite `f32` between −16384 and 16384. Drawing rounds to the nearest pixel with ties away from zero.

### `sdl.rect`

Build a box from a position and the number of pixels across and down. Width and height can each be at most 16384. A box with either extent zero paints nothing.

### `sdl.draw_points`

Plot up to 4096 positions on a copy of the input image. Duplicates apply the chosen color repeatedly. Use `"none"` to replace a pixel or `"blend"` to use source opacity.

### `sdl.draw_lines`

Connect two to 4096 points in order. The result is one pixel wide. Repeat the first point at the end to close a path. Choose from the [surface blend modes](../sdl.md#paint-a-surface).

### `sdl.fill_rects`

Paint a list of up to 4096 boxes in order. A box that crosses the edge is clipped to the canvas. Overlapping boxes combine according to the blend mode. The input image stays available.

## Paint a triangle from three colors

Send one white pixel and three colored vertices to the software renderer. Sample the result inside and outside the face. A fully covered pixel has alpha 255. The bottom right stays clear.

```rustv playground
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

### `sdl.vertex`

Create a vertex at a canvas position in pixels. Its `u` and `v` coordinates run from 0 at the left and top of the texture to 1 at the right and bottom. Specify a tint in `0xRRGGBBAA` form. White at full opacity preserves the sampled color.

### `sdl.geometry`

Draw groups of three indices into a copy of the canvas and return the new image. Pass `list<int>()` to take consecutive triples of vertices. Shared edges are covered once. Invalid indices and non-finite coordinates fail before painting starts. See the [software renderer](../sdl.md) for limits.

## Tint a cropped copy

Two blue pixels in a strip can become a whole row. Here we shrink the strip for the first row and tint the cropped copy on the second.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let strip = image_from_pixels(4, 1, [0xff0000ff, 0x0000ffff, 0x0000ffff, 0x00ff00ff])?;
    let blank = sdl.surface(2, 2, 0x142254ff)?;
    let top = sdl.blit(blank, strip, sdl.rect(0.0, 0.0, 2, 1), 0xffffffff, "none")?;
    let crop = sdl.rect(1.0, 0.0, 2, 1);
    let box = sdl.rect(0.0, 1.0, 2, 1);
    let result = sdl.blit_region(top, strip, crop, box, 0xffff70ff, "blend")?;
    print(int_text((image_pixel(result, 0, 0) >> 8) & 255));
    print(int_text((image_pixel(result, 1, 1) >> 8) & 255));
    return ok(());
}
```

```text
255
112
```

### `sdl.blit`

Scale an entire source image into the target box using nearest-neighbor sampling. The result keeps the canvas dimensions and leaves the inputs available. Use `0xffffffff` for full color.

### `sdl.blit_region`

Copy a box from a sprite sheet into a box on the canvas. Each side must be 1 to 16384 pixels. The crop must fit fully inside the sheet. The destination may extend past the edges. See [clipping and tint](../sdl.md#copy-part-of-an-image).

## Swap a palette

Four two-bit pixels fit in one byte. Reverse the order of the inks to recolor the same packed tile. Check that converting the picture back recovers the four original marks.

```rustv playground
use std sdl;
use std encoding;

fn main() -> result<unit> {
    let spec = sdl.index_spec(2, "msb")?;
    let tile = sdl.pack_indices(hex"00010203", 4, 1, spec)?;
    let colors = [0, 0xf8434aff, 0xffcc50ff, 0x1b244aff];
    let picture = sdl.indexed_image(tile, 4, 1, spec, colors)?;
    let saved = sdl.encode_indexed(picture, spec, colors)?;
    print(int_text(sdl.index_bytes(4, 1, spec)?));
    print(encoding.hex(saved));
    print(encoding.hex(sdl.unpack_indices(saved, 4, 1, spec)?));
    return ok(());
}
```

```text
1
1b
00010203
```

### `sdl.index_spec`

Choose 1, 2, 4 or 8 bits per pixel and an order of `"msb"` or `"lsb"`. High bits first puts the first two-bit index in bits 7 and 6. Low bits first puts it in bits 1 and 0. Each row begins on a byte boundary.

### `sdl.index_bytes`

Count the bytes in the tile. A row of five two-bit pixels needs two bytes. Three such rows take six bytes.

### `sdl.pack_indices`

Pack one byte per pixel into the selected bit depth. Values must fit, and the input must cover exactly the declared dimensions. Trailing bits on each row are cleared.

### `sdl.unpack_indices`

Expand the packed rows to one byte per index, ignoring row padding. Supply exactly the size from `sdl.index_bytes`.

### `sdl.indexed_image`

Replace each index with its `0xRRGGBBAA` color. The palette can have fewer entries than the depth allows if every index has a color. To draw directly, see [packed sprites](../lantern.md#load-a-packed-sprite).

### `sdl.encode_indexed`

Pick each pixel’s closest color by squared RGBA distance. Ties favor the earlier palette entry. Supply at least one color and at most `2^bits`. The output stores the packed indices alone.

## Measure a recording across midnight

Start one millisecond before midnight on Leap Day. Advance by 96 sample frames at 48 kHz. The counter wraps past its maximum after 48 frames. See [the timer guide](../sdl.md#connect-a-date-to-a-timer) for local offsets and the Unix epoch.

```rustv playground
use std sdl;

fn main() -> result<unit> {
    let march = sdl.date(2024i64, 3, 1)?;
    let start = sdl.timestamp(march)? - 1000000i64;
    let counter = 0xffff_ffff_ffff_ffd0;
    let elapsed = sdl.ticks_ns(counter, 48, 48000)?;
    let some(span) = to_i64(elapsed) else { return err("Recording too long"); };
    let end = start + span;
    let time = sdl.utc(sdl.from_filetime(sdl.to_filetime(end)));
    print(int_text(elapsed));
    print(int_text(sdl.ticks_ms(counter, 48, 48000)?));
    print(int_text(time.month));
    print(int_text(time.day));
    print(int_text(sdl.day_info(time)?.day_of_year));
    return ok(());
}
```

```text
2000000
2
3
1
60
```

### `sdl.date`

Create midnight UTC for a Gregorian year, month and day. Use an `i64` year in the signed 32-bit range. Month and day start at one. An impossible date returns an error.

### `sdl.day_info`

Read the written date’s weekday, day of year, month length and signed day count since January 1, 1970. The clock and offset do not affect these fields.

### `sdl.timestamp`

Convert a date and time to signed nanoseconds since the Unix epoch. An offset east of UTC is positive. Invalid fields or a timestamp outside the signed 64-bit range return an error.

### `sdl.utc`

Split signed nanoseconds since the Unix epoch into UTC fields. A negative timestamp keeps a nonnegative fraction of a second.

### `sdl.to_filetime`

Convert signed Unix nanoseconds into Windows ticks of 100 nanoseconds since 1601. Sub-tick fractions truncate toward zero.

### `sdl.from_filetime`

Convert a Windows tick count to Unix nanoseconds. Values outside the supported range clamp to the nearest representable whole tick.

### `sdl.ticks_ns`

Scale the unsigned difference between two counter readings to whole nanoseconds. Supply a frequency of 1 to 4,294,967,295 Hz. The readings and result wrap at 64 bits.

### `sdl.ticks_ms`

Measure the same interval in whole milliseconds. This scales the counter readings directly, so long intervals still work when the nanosecond result would overflow.
