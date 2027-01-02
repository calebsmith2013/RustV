# Art, sound and project files

To draw directly in your source, use the [pixel editor](lantern-sketch.md#paint-the-kitten). It updates the rows and palette in `lantern.pixel_art` and can save a transparent PNG.

For a moving character, [draw two poses](lantern-sketch.md#animate-a-pair-of-claws) and choose **Sheet PNG**. Load the sheet once and choose a pose for each frame with `lantern.animate`.

[Take the Star Ferry](index.html#play/ferry). Tap the water to turn the boat. The skyline is drawn with Lantern shapes. Three small files supply the boat, its whistle and the sign above the harbor.

![A red and blue ferry passes a waterfront at dusk](assets/star-ferry.png)

To get the source and all three files from the compiler, run the following
commands with the [offline manual](lantern-web.md#export-from-the-terminal).

```sh
rustv1 new --lantern --template ferry harbor
rustv1 web --playground harbor -o harbor.html
```

Edit `harbor/ferry/greeting.txt` and repeat the second command to rename
the boat. Keep the `ferry` directory beside `main.rv` when moving the project.

## Put your name over the harbor

1. Open **Files** at the bottom of the editor. The list shows the three attachments for this lesson.
2. Find `ferry/greeting.txt`, choose **Edit text**, enter a short title and choose **Save text**. Try `CLOUD POST` or your initials.
3. Choose **Listen** on `ferry/horn.wav` for a preview. Choose **Done**, then **Run**.
4. Turn on the game’s sound and tap the water. Try changing the playback rate or the pitch of the whistle.

Use **Download** to keep a project ZIP. Extract it, open a terminal in the folder with `main.rv` and try these commands with the [Lantern Web SDK](lantern-web.md).

```sh
rustv1 run .
rustv1 preview --frame 17 . -o harbor.png
rustv1 web . -o ferry.html
```

The compiled game has its own copy of the art, audio and title. Send the game to a different folder and it will still run. Editing an asset changes the next build.

## Restore the picture in Aurora Post

[Open Aurora Post](index.html#play/aurora) and try to deliver the postcard in four swaps. Look for the edge of the roof, then follow the reflection across the water.

![Six mixed strips of a mountain lake, a glowing cabin and the northern lights](assets/aurora-post.png)

Drag a strip onto another or tap any two strips. The mint outline marks the cursor and the gold outline marks a held piece. Select the held piece again to put it down. **Peek** shows the complete picture. **Undo** remembers the last 32 moves. Each new **Mix** has a five-swap solution.

| Action | Keyboard | Controller |
| --- | --- | --- |
| Move and pick | Left, Right and Space | D-pad and south |
| Put down a piece | Backspace | East |
| Peek and return | P | North |
| Undo | Z | West |
| Mix | N | Start |

In the source, `use lantern as art;` gives Lantern a [short name](language.md#short-module-names). The program decodes `post/aurora.bmp` once, cuts it into six strips with `raster.crop` and saves the rows as RGBA bytes. A swap calls [`sdl.update_pixels`](sdl.md#read-padded-rows) twice, then builds a sprite with `art.rgba_sprite(192, 112, card.pixels)?`. The next frame reuses that sprite until another strip moves.

Try replacing the attachment with your own 192 by 112 picture. Keep the path `post/aurora.bmp` or edit the path in `embed_bytes` to match the new name. `raster.decode` reads the header, so a PNG or QOI file works too. To redraw the original in RustV, save [the art program](../examples/lantern/aurora_asset.rv) to an empty folder and run `rustv1 run aurora_asset.rv` with the Lantern SDK. It writes `aurora.bmp` there.

### Make a sprite from bytes

Use `lantern.rgba_sprite(width, height, pixels)?` for tightly packed rows, starting at the top left. Supply exactly four bytes per pixel, in red, green, blue, alpha order. The sprite keeps its own pixels. Editing the buffer later leaves that sprite alone.

```rustv playground id=rgba-pair
use lantern as art;

fn main() -> result<unit> {
    let mut pixels = hex"ffc344ff53dccfff";
    let pair = art.rgba_sprite(2, 1, pixels)?;
    pixels[3] = 0;
    let dots = art.rgba_sprite(2, 1, pixels)?;
    let page = art.frame(192, 128)?;
    art.clear(page, 0x14162c);
    art.blit(page, pair, 16.0, 12.0, 160, 46)?;
    art.blit(page, dots, 16.0, 70.0, 160, 46)?;
    return ok(());
}
```

The gold rectangle disappears only on the lower row. Change `pixels[3]` to `128` to make it translucent. In the playground, a byte buffer holds up to 128 KiB, enough for 32,768 RGBA pixels. Each side is limited to 512 pixels.

## Draw a tile in Pocket Pixels

Open [Pocket Pixels](index.html#play/pocket) and press **Run**. This drawing tool is itself a [RustV program](tutorials/pocket_pixels.rv). A 16 by 16 tile with four inks occupies 64 bytes. The three previews use the same drawing with different palettes.

![A fox on the Pocket Pixels drawing grid with orange, turquoise and violet previews](assets/pocket-pixels.png)

Look at `stroke` to see how the program saves up to 32 edits with
[`history.Timeline<bytes>`](api/history.md). The first pixel that changes
starts a new entry. The rest of the drag edits `tile.current`. Painting
an unchanged color leaves **Redo** available. Try setting the limit in
`history.start(dots, 32)` to two.

1. Choose a swatch below the previews and drag on the grid. The slashed swatch erases a pixel. Each stroke takes one **Undo**, even if you drag across the whole tile.
2. Choose a palette by clicking a preview. **Clear** starts a blank tile and **Reset** restores the fox. You can undo either operation.
3. Choose **Export code** and open **Console**. Copy the last line beginning with `let icon =`. The standalone web player offers **Copy output** and, after several exports, **Copy last line**. The desktop version prints the same line in your terminal.
4. Add `use lantern;` and `use std sdl;` to your game. Paste the line inside your fallible `main` function, before `lantern.run`. Store `icon` in the game state and draw it with `lantern.blit(page, icon, 20.0, 12.0, 64, 64)?;`. A whole-number scale keeps the edges sharp.

To try the whole workflow, choose **Replays → Watch example**. A brush stroke crosses the fox. The replay undoes and redoes it, returns to the original drawing, selects Lagoon and prints the code. Keep the exported line before closing the tab. Unexported edits live only in this run.

| Action | Keyboard | Gamepad |
| --- | --- | --- |
| Move and paint a pixel | Arrows and Space | D-pad and South |
| Next brush | B | West |
| Next palette | P | Right shoulder |
| Undo or redo | Z or Y | North or East |
| Export the current tile | E | Start |

For details on row padding and palette entries, see [packing a sprite](sdl.md#pack-a-sprite-into-a-few-bytes). [Loading a packed sprite](lantern.md#load-a-packed-sprite) shows a complete program with two variants of one tile.

## Weave a tile with a callback

[Open the loom](index.html#play/loom). In the call to `lantern.pattern`, change `ember` to `lagoon` and press **Run**. This changes the colors across all 18 tiles. Edit `thread` to change the design itself.

![A repeating cloth of coral diamonds with a gold border](assets/loom.png)

`lantern.pattern(width, height, ink)` calls `ink(x, y)` once for each pixel, moving left to right across each row from the top. Pass the name of a function that takes two `int` values and returns an `int` color in `0xRRGGBBAA` order. An alpha of `00` leaves the background visible. Use `ff` for an opaque pixel.

Both dimensions must be between 1 and 512. An invalid size fails before the first call. A color larger than `0xffffffff` stops the operation at that pixel. The result is an `image`. For a game, convert the image to a sprite once and reuse it between frames.

Try this two-color pattern with the core SDK or paste it into the playground. It prints `clear` because the top left pixel is transparent.

```rustv playground id=loom-checks
use lantern;

fn checks(int x, int y) -> int {
    return if (x + y) % 2 == 0 { 0 } else { 0xffbd62ff };
}

fn main() -> result<unit> {
    let tile = lantern.pattern(8, 8, checks)?;
    if image_pixel(tile, 0, 0) == 0 { print("clear"); }
    return ok(());
}
```

```text
clear
```

To save the tile as a PNG, add `use std io;` and replace the print and final return with `return io.write_bytes(lantern.texture_encode_png(tile));`. Run `rustv1 run checks.rv > checks.png` in a terminal. Keep printed text out of the image stream.

To modify existing pixels, [recolor a sprite](api/lantern.md#recolor-a-sprite-with-a-fragment-shader)
with `lantern.shade`. The callback gets the original RGBA color as a
third argument. Copy its low byte to preserve partially transparent edges.

## Load files at startup

When you need a sprite, use `let boat = lantern.decode_sprite(embed_bytes("ferry/boat.png"))?;`. The [Star Ferry lesson](index.html#play/ferry) loads the boat once and keeps it in the game state. If you want to crop, recolor or inspect its pixels first, decode an `image` as shown below.

Use `embed_bytes` for images, audio or other binary data. Use `embed_text` for a UTF-8 string. Both take a quoted path. RustV reads the data when compiling the program. The path starts at the folder containing the source file with that call. The working directory at launch can be anywhere.

```rustv playground id=embedded-boat assets=ferry
use lantern;
use std raster;

fn main() -> result<unit> {
    let art = raster.decode(embed_bytes("ferry/boat.png"))?;
    let boat = lantern.sprite(art);
    let whistle = lantern.sound(embed_bytes("ferry/horn.wav"))?;
    let title = embed_text("ferry/greeting.txt");
    let page = lantern.frame(112, 60)?;
    lantern.clear(page, 0x436697);
    lantern.blit(page, boat, 0.0, 0.0, 112, 60)?;
    print(title);
    print(int_text(image_width(art)));
    return ok(());
}
```

```text
STAR FERRY
28
```

The second line gives the original image width in pixels. A missing file, a malformed path or invalid UTF-8 in `embed_text` is a build error. An unreadable picture or WAV is a runtime error from the decoder, so keep the `?` on those calls. In a live game, keep the decoded [sprites](lantern.md#draw-and-animate-sprites) and [sounds](lantern-music.md#bring-a-recording) in your starting state.

### Add your own files

To replace the expression after `let boat = `, select it in the editor, then open **Files** and choose **Insert sprite**. The inserted expression needs `use lantern;` and a function returning a `result`. It also works with an alias such as `use lantern as art;`. The browser reads PNG, QOI and [BMP](sdl.md#keep-a-transparent-bitmap) images up to 512 pixels per side.

Select **Choose files** or drop files into the Files dialog. Use **Rename** to set the path that the program will see, such as `art/moon.png`. Place your cursor in the editor before opening the dialog. **Insert bytes** and **Insert text** paste the corresponding RustV expression there. After renaming a file, update any old paths in the source.

For example, to try your own boat, remove `ferry/boat.png` in a copy of the lesson. Add a PNG, then rename the attachment to `ferry/boat.png`. A transparent 28 by 15 pixel image fits the ferry’s proportions. Keep both dimensions at most 512 pixels for the browser.

To make a fresh set of files with RustV, download [the ferry asset generator](../examples/lantern/ferry_assets.rv). Save it in an empty folder and run `rustv1 run ferry_assets.rv` there. It writes `boat.png`, `horn.wav` and `greeting.txt` in the working directory. Edit the palette, the drawing or the three frequencies and run it again. The generator replaces those three files each time.

## Move a project between the browser and the SDK

| Action | Contents |
| --- | --- |
| **Download** without files | A single `main.rv`. |
| **Download** with files | A ZIP with `main.rv` and every attachment in its project folder. |
| **Files → Open a RustV project ZIP** | Reopen an unchanged ZIP saved by the playground. Review the source before choosing **Run**. **Undo** restores the previous draft. |
| **Share** | The link contains code and inputs. Original lesson files come from the site. Download a ZIP for a project with custom files. |
| **Canvas → HTML** | A playable page with source, all attached files, arguments, input and the teaching interpreter. Use **Save RustV project** inside it to recover the ZIP. |
| `rustv1 web` | A compiled game that includes the data referenced in the source. The SDK also supports [an example replay](lantern-web.md#compile-a-game-with-the-sdk). |

The playground holds attachments in the current tab’s memory. Download your project before reloading or closing the page. Check every attachment before giving a ZIP or HTML file to anyone. Embedded data is readable by a recipient, including when it is part of compiled code.

## File limits and paths

Use `/` between folders and keep files below the source directory. Avoid absolute paths, empty components, `.`, `..` and escapes. Desktop builds require ordinary asset files and directories; symbolic links and Windows reparse points in an embedded asset path are rejected. Replace a linked asset with a regular file under the source directory before building. The compiler supports 512 assets and 32 MiB of embedded data per program. The browser editor accepts 32 attached files, at most 128 KiB each and 1 MiB together. Choose short portable names. `main.rv` is reserved for the program.

On desktop, use [the standard filesystem API](standard.md) for data that must stay editable after compilation. A browser game has access only to data provided to it. It cannot open arbitrary files on the player’s computer.
