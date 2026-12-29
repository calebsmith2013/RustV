# Read, draw and write PC Screen Fonts

Import `use std psf;` to work with PC Screen Fonts, the bitmap fonts that the Linux console loads with `setfont` and that many hobby kernels embed for their first text output. Each glyph is a grid of pixels stored row by row. A row takes whole bytes and the leftmost pixel is the high bit of the first byte. Fonts in `/usr/share/consolefonts` and `/usr/share/kbd/consolefonts` are often gzip-compressed; decompress them with [`gzip`](gzip.md) before parsing.

PSF1 has a 4-byte header, glyphs 8 pixels wide and 256 or 512 glyphs. PSF2 has a 32-byte little-endian header and any number of glyphs up to 64 pixels wide. Either version can carry a Unicode table that maps characters and combining sequences to glyphs. The layouts follow `psf.h` from the kbd project. The [module is written in RustV](../../core/psf/psf.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Read a console font

`parse` checks the header, the glyph data and the complete Unicode table before returning a font. `lookup` finds the glyph for a character or a sequence. `render` draws a line of text as rows of characters, which helps when testing a console without a screen. Characters with no glyph use the glyph for U+FFFD, then the one for `?`, then glyph 0.

```rustv
use std psf;

fn main() -> result<unit> {
    let box = hex"f8888888f8";
    let font = psf.make(5, 5, [box, hex"8888f88888", hex"f8202020f8"],
        [["\u{fffd}"], ["H"], ["I", "\u{399}"]])?;
    let loaded = psf.parse(psf.encode(font)?)?;
    let size = f"{psf.width(loaded)}x{psf.height(loaded)}";
    print(f"PSF{psf.version(loaded)}: {psf.glyph_count(loaded)} glyphs of {size}, Unicode table {psf.has_unicode(loaded)}");
    let iota = option_unwrap_or(psf.lookup(loaded, "\u{399}"), 0);
    print(f"glyph {iota} draws {text_join(psf.unicode(loaded, iota), " and ")}");
    for line in psf.render(loaded, "HI!", "#", ".") { print(line); }
    ok(())
}
```

```text
PSF2: 3 glyphs of 5x5, Unicode table true
glyph 2 draws I and Ι
#...###########
#...#..#..#...#
#####..#..#...#
#...#..#..#...#
#...###########
```

### `psf.parse`

`parse(bytes data) -> result<psf.Font>` reads PSF1 or PSF2. It rejects unknown magic numbers, PSF1 mode bits above 7, a PSF2 version other than 0 or flags other than the Unicode table bit, a PSF2 header shorter than 32 bytes or longer than the data, widths outside 1–64, heights outside 1–256, glyph counts outside 1–65,536, a PSF2 glyph size that is not `height * ceil(width / 8)`, truncated glyphs or tables, empty sequences, invalid UTF-8 in a PSF2 table and surrogates in a PSF1 table. Bytes after the last glyph or table entry are ignored.

### `psf.version`

`version(psf.Font font) -> int` returns 1 or 2 for a parsed font and 2 for a font from `psf.make`.

### `psf.width`

`width(psf.Font font) -> int` returns the glyph width in pixels.

### `psf.height`

`height(psf.Font font) -> int` returns the glyph height in pixels.

### `psf.glyph_count`

`glyph_count(psf.Font font) -> int` returns the number of glyphs.

### `psf.has_unicode`

`has_unicode(psf.Font font) -> bool` reports whether the font has a Unicode table.

### `psf.lookup`

`lookup(psf.Font font, text value) -> option<int>` returns the first glyph whose table entry lists `value`, which can be one character or a sequence such as a letter and a combining accent. Without a table, glyph `n` stands for code point `n`, as in the Linux console.

### `psf.unicode`

`unicode(psf.Font font, int index) -> list<text>` returns the characters, then the sequences, listed for a glyph. It is empty without a table or for an index outside the font.

### `psf.render`

`render(psf.Font font, text value, text ink, text blank) -> list<text>` returns one line per pixel row, with `ink` for set pixels and `blank` for clear ones. Each character in `value` is looked up separately.

## Draw a glyph on a framebuffer

`row` returns one row of a glyph as an integer whose bit `width - 1 - x` holds pixel `x`, which is the shape a kernel needs to copy pixels into a framebuffer. `pixel` tests one pixel and `glyph` returns the stored bytes.

```rustv
use std psf;
use std encoding;

fn main() -> result<unit> {
    let font = psf.make(8, 4, [hex"183c6642"], list<list<text>>())?;
    let mut screen = [for _ in 0..4 { [for _ in 0..12 { "." }] }];
    for y in 0..psf.height(font) {
        let bits = option_unwrap_or(psf.row(font, 0, y), 0);
        for x in 0..psf.width(font) {
            if ((bits >> (psf.width(font) - 1 - x)) & 1) == 1 { screen[y][x + 2] = "@"; }
        }
    }
    for line in screen { print(text_join(line, "")); }
    print(f"pixel (3, 0) set: {psf.pixel(font, 0, 3, 0)}");
    print(encoding.hex(option_unwrap_or(psf.glyph(font, 0), hex"")));
    ok(())
}
```

```text
.....@@.....
....@@@@....
...@@..@@...
...@....@...
pixel (3, 0) set: true
183c6642
```

### `psf.row`

`row(psf.Font font, int index, int y) -> option<int>` returns row `y` of glyph `index` without its padding bits, or `none()` outside the font.

### `psf.pixel`

`pixel(psf.Font font, int index, int x, int y) -> bool` returns whether a pixel is set. Positions outside the glyph or the font are clear.

### `psf.glyph`

`glyph(psf.Font font, int index) -> option<bytes>` returns the stored rows of one glyph, `height * ceil(width / 8)` bytes, or `none()` for an index outside the font.

## Build a font for a kernel

`make` checks glyph sizes and the table, and puts each glyph's single characters before its sequences. `encode` always writes PSF2. `encode_psf1` writes the older format when the font fits it, for tools and kernels that only read PSF1.

```rustv
use std psf;
use std bytes;

fn main() -> result<unit> {
    let glyphs = [for g in 0..256 { if g == 0x41 { hex"183c66667e666600" } else { hex"0000000000000000" } }];
    let table = [for g in 0..256 { if g == 0x41 { ["A", "\u{391}", "\u{410}"] } else { list<text>() } }];
    let font = psf.make(8, 8, glyphs, table)?;
    print(f"PSF2 {bytes.len(psf.encode(font)?)} bytes, PSF1 {bytes.len(psf.encode_psf1(font)?)} bytes");
    let wide = psf.make(9, 8, [for _ in 0..256 { hex"00000000000000000000000000000000" }], list<list<text>>())?;
    match psf.encode_psf1(wide) {
        ok(data) { print("written"); }
        err(problem) { print(problem); }
    }
    ok(())
}
```

```text
PSF2 2341 bytes, PSF1 2570 bytes
PSF1 glyphs are 8 pixels wide
```

### `psf.make`

`make(int width, int height, list<bytes> glyphs, list<list<text>> unicode) -> result<psf.Font>` builds a font from glyph bitmaps of `height * ceil(width / 8)` bytes each. Pass an empty table, or one list of characters and sequences per glyph. It rejects empty entries and the same limits as `parse`.

### `psf.encode`

`encode(psf.Font font) -> result<bytes>` writes a PSF2 font with a 32-byte header. Fonts written by `encode` parse back to an equal font.

### `psf.encode_psf1`

`encode_psf1(psf.Font font) -> result<bytes>` writes PSF1. It needs glyphs 8 pixels wide, exactly 256 or 512 glyphs and table characters no higher than U+FFFD. It writes the sequence flag in place of the single-character table flag when a sequence is present. This follows the [kbd font writer](https://github.com/legionus/kbd/blob/master/src/libkfont/psffontop.c). The reader also accepts existing fonts that set both flags.
