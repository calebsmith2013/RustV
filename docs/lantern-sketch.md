# Your first Lantern sketch

[Spin a spiral of stars](index.html#play/stars). Drag anywhere on the sky to move the spiral. Change `const TIPS = 5;` to `const TIPS = 7;` and press **Run**, or use [Tune](playground.md#tune-a-program) to change the points and sky colors together. The same number changes the shapes on screen and the line in the console.

## Start with one moving shape

A sketch is a function that draws one frame. Lantern calls it again with fresh input and a clock. This one rocks a star from left to right. Hold down the pointer to make the star follow it.

To look up a shape as you work, type `art.` in the drawing function. Choose [Calls](playground.md#find-a-call-while-editing) or press Ctrl + Space for signatures and help with imports.

```rustv playground id=rocking-star
use lantern as art;
use std tween;

fn draw(art.Frame page, art.Input event) -> result<unit> {
    art.backdrop(page, 0x20183f, 0x9e527a)?;
    let t = tween.smooth(tween.ping_pong(event.elapsed));
    let x = tween.lerp(36.0, 220.0, t);
    let spot = if event.left { art.pointer(event) } else { art.Vec2(x, 66.0) };
    art.star(page, spot, 5, 24.0, event.elapsed, 0xffdc79)?;
    art.caption(page, 118.0, 1, "CATCH A STAR", 0xfff0cd)
}

fn main() -> result<unit> {
    art.sketch("Catch a star", 256, 144, draw)
}
```

`use lantern as art;` gives a short name to the module in this file. You can use it for types like `art.Frame` and calls like `art.star`. The `?` returns a drawing error to the caller. Leave the semicolon off `art.caption` to [return its result](language.md#return-a-blocks-value) from `draw`. The last line of `main` does the same with `art.sketch`.

| Try changing | What to look for |
| --- | --- |
| `tween.ping_pong(event.elapsed * 2.0)` | The star crosses the sky twice as fast. |
| `tween.smooth` to `tween.bounce_out` | The star rebounds near one end of the path. |
| `art.star` to `art.polygon` | The five points become a solid pentagon. |
| The angle argument to `-event.elapsed` | The spin changes direction. Angles here are radians. |

The first frame starts at zero seconds. Each call adds its `event.dt` to the time for the next frame. A replay supplies those same time steps, so your drawing follows the recording even if you step through it slowly. [Explore more curves](api/tween.md) or [read the star spiral](tutorials/stars.rv).

## Paint with a callback

Try an [inline callback](language.md#inline-callbacks). Press and drag to
leave a trail of stars. Lift the pointer and the stars stay where you
painted them. Run again for a fresh sheet.

```rustv playground id=star-brush
use lantern as art;

fn main() -> result<unit> {
    let colors = [0xffe06a, 0xf7749d, 0x63e3c2];
    art.sketch("Star brush", 256, 144, |paper, e| {
        if e.frame == 0 { art.backdrop(paper, 0x211631, 0x503c70)?; }
        if e.left {
            let ink = colors[e.frame / 12 % 3];
            return art.star(paper, art.pointer(e), 5, 9.0, e.elapsed, ink);
        }
        art.star(paper, art.center(paper), 5, 9.0, 0.0, 0xffe06a)
    })
}
```

The block after `|paper, e|` can read the palette from `main`. The
`return` inside the block finishes one drawing pass. Lantern calls it
again on the next frame.
Lantern keeps the frame between calls. Drawing the backdrop just once
keeps the paint from disappearing. Try changing `12` to `3` to cycle
through the three colors faster.

## Add a burst

Try the [fountain](api/lantern.md#draw-a-burst-of-light). A burst needs
an origin, a color and a seed. To set off one burst when the player
scores, store `art.burst(spot, 0xffdb75, event.frame)` and the current
`event.elapsed` in your game state. Draw it once per update with
`art.draw_burst(page, light, event.elapsed - started)?;`.

Reusing the same seed keeps every spark on its own path. The drawing
stops automatically after `light.duration` seconds. To replace the dots
with your own sprites, [sample the positions](api/lantern.md#sample-a-burst).

## Send a light show

Open [Sky Parade](index.html#play/parade). Choose **New**, press Space,
then choose **Code**. The four digits `80D8` describe one gold light.
Pick another color and tap the sky. Each tap adds four more digits.
The show keeps the six most recent lights and plays them on a loop.

* **Undo** (Z or Backspace) brings back the previous six lights, even
  after **New**. **Redo** (Y) moves forward again. The game keeps the
  last 16 edits with [`std history`](api/history.md).
* To keep a picture, tap the water to hide the palette. Pause at the
  right moment and choose **Save PNG** below the canvas.
* To send the show, tap the water again and choose **Code**. Copy the
  digits from the console. A friend can paste them into **POSTCARD** in
  [Tune](playground.md#tune-a-program) and choose **Apply & run**.
  Try `40C8C0E392856B11` to get the original four lights back.

The [source](../examples/lantern/parade.rv) divides the sky into a
128 × 64 grid. Seven bits select a column, six select a row and three
select one of eight colors. Together they fit in two bytes. The game
uses [`encoding.uint_be`](index.html#api/encoding.uint_be) to write
each light and [`encoding.read_uint_be`](index.html#api/encoding.read_uint_be)
to read it back. The same number seeds the spark paths. The code saves
the lights in order. To preserve the timing of your taps as well, make
a [replay](lantern.md#record-and-replay-a-game).

In `open_card`, a [list comprehension](language.md#collect-a-loop-into-a-list)
reads two bytes per light. If a pair is incomplete, `?` returns an
error from `open_card` before the program draws a partial show.

With the Lantern SDK, pass a code after `--` to see the show or save
one frame from the command line.

```sh
rustv1 new --lantern --template parade harbor
rustv1 run harbor -- 80D8
rustv1 preview harbor --frame 4 -o harbor.png -- 40C8C0E392856B11
```

## Pick a starter

Every [gallery project](index.html#gallery) is also a built-in template.
Try one in the playground or start a local copy with `rustv1 new --lantern`.
The compiler writes `main.rv` and any art or sounds the game uses. It
leaves existing files alone.

| Template | Open in the playground | First edit |
| --- | --- | --- |
| `sketch` | [Star Spiral](index.html#play/stars) | Change the shape or the sky colors. |
| `glow` | [Paper lantern](index.html#play/glow) | Increase the speed of the paper shade. |
| `sprite` | [Butterfly](index.html#play/flutter) | Paint both poses, then change the rate. |
| `music` | [Pocket bells](index.html#play/bells) | Tune the first bell from 440 to 330. |
| `garden` | [Moon Garden](index.html#play/garden) | Shift a melody over the bass and try a different instrument. |
| `loop` | [Loop Lab](index.html#play/loop) | Choose two beats and save them as a WAV file. |
| `ferry` | [Star Ferry](index.html#play/ferry) | Put your name in `ferry/greeting.txt`. |
| `aurora` | [Aurora Post](index.html#play/aurora) | Put the six strips in order, then try your own picture. |
| `stack` | [Pancake Club](index.html#play/stack) | Paint the kitten or speed up the moving pancake. |
| `honey` | [Honey Trail](index.html#play/honey) | Guide a bee to three flowers, then move a bush. |
| `jelly` | [Jelly Jam](index.html#play/jelly) | Tune a reef of jellyfish, then design a puzzle of your own. |
| `terrarium` | [Tiny Terrarium](index.html#play/terrarium) | Draw three cells and make them blink. |
| `peaks` | [Pocket Peaks](index.html#play/peaks) | Travel to a moonlit lake and change the shape of the mountains. |
| `parade` | [Sky Parade](index.html#play/parade) | Fill the sky with sparks and send a friend the code. |
| `lily` | [Lily Lights](index.html#play/lily) | Hop after five fireflies, then change the tune. |
| `lens` | [Moon Lens](index.html#play/lens) | Photograph three moons and paint your own planets. |
| `cove` | [Firefly Cove](index.html#play/cove) | Collect the five sparks and listen for the melody. |
| `tea` | [Tea Break](index.html#play/tea) | Brew a cup, switch tabs and come back to the paused timer. |
| `sunskip` | [Sunskip](index.html#play/sunskip) | Change the jump button and check the prompt. |
| `pearlight` | [Pearlight](index.html#play/pearlight) | Give Pip a faster stride in [the orchard](#bring-the-harvest-home). |
| `mail` | [Air Mail](index.html#play/mail) | Draw a new route through the islands. |
| `night` | [Night Line](index.html#play/night) | Hop between the cables to pick up stars. |
| `carp` | [Sky Carp](index.html#play/carp) | Turn on the mesh and change the wind. |
| `rose` | [Rose Window](index.html#play/rose) | Grow a flower by pinching or dragging. |
| `kingfisher` | [Kingfisher Pond](index.html#play/kingfisher) | Swap the bird’s palette and change its scale. |

```sh
rustv1 new --lantern --list
rustv1 new --lantern --template sketch night
rustv1 check night
rustv1 web --playground night -o night.html
```

Omit `--template` to start with `glow`. The core development SDK can
create and check every starter offline. The last command uses the
[offline manual](lantern-web.md#export-from-the-terminal) to make a game
you can open in a browser. You can also open `night/main.rv` directly in
the [playground](playground.md).

The gallery names `stars`, `flutter` and `bells` also work for `sketch`,
`sprite` and `music`. For a project marked `[demo]` in `--list`, add
[`--with-demo`](lantern-web.md#include-a-demo) to get a recording you can
play after changing the rules.

Add `--with-tests` to any starter to try its rules from the terminal.
For example, Tiny Terrarium uses `grow` to decide which cells sprout.

```sh
rustv new --lantern --template terrarium --with-tests sprouts
rustv test sprouts
rustv play sprouts --tests
```

Open `sprouts/growth_test.rv`. Try changing the expected value in
`test.equal(grow(0, 3), 1)` to `0`. Save to see which rule failed.
Restore `1` before changing the game itself. The separate test files stay
out of the game you share with `rustv package`.

With the [Lantern SDK](lantern.md#start-a-game), use `rustv1 run night`
to open a native window. Press Escape to close a sketch. To render a PNG,
run `rustv1 preview night --frame 30 -o night.png`. The Lantern Web SDK
can also compile the game with `rustv1 web night -o night.html`.

## Paint the kitten

![A pixel cat watches a tower of five pancakes with butter and syrup](assets/pancake-club.png)

1. Open [Pancake Club](index.html#play/stack). Choose **Sprites** below the source. The game pauses while you paint.
2. Choose **kitten** and select color **2**. Type `#ac9de9` in the color field and press Enter to turn the orange fur lavender. Changing a palette entry recolors every pixel that uses it.
3. Choose **Pen** and a light color to add spots. **Fill** replaces connected pixels of one color. **Erase** makes a pixel transparent. One **Undo** removes a whole brush stroke.
4. Choose **coffee** to edit the mug. Your edits to the kitten stay in the dialog. **Apply & run** updates the RustV source for both and starts the game. **Apply** lets you inspect the code before running. **Cancel** discards the edits in the dialog.
5. To save a drawing separately, choose **PNG** in the preview. Use **Download** in the main editor to keep your program.

To paint with a keyboard, tab to the grid, move with the arrows and press Space. Use **0** through **F** to select a palette entry, Delete to erase, and Ctrl or Command + Z to undo.

The editor recognizes `pixel_art` calls with literal rows and a list of RGB colors. Each digit names a color. A dot or space is clear. You can paint up to 64 × 64 pixels with 16 colors. Larger sprites up to 512 × 512 and computed palettes work in [RustV source](api/lantern.md#turn-a-pixel-grid-into-a-sprite). If your program has no literal art, **Sprites** opens a blank grid. Applying it adds a helper such as `tile()`. Call it once when creating your game state and pass its sprite to `art.stamp(page, sprite, x, y, 3)?;` for a threefold enlargement.

Palette entries can use a color declared in the same file, such as
`const INK = 0x1d193b;`. Open [Pearlight](index.html#play/pearlight)
and select **panda** in **Sprites**. Recolor swatch **0** to give Pip a
new outline. Applying that edit replaces only that use of `INK` with
a color value. To change the outline and every other use of `INK`
together, leave the swatch alone and edit `INK` in [Tune](playground.md#tune-a-program).

## Animate a pair of claws

Run the sketch and drag the crab along the beach. One drawing has raised claws and the other has lowered claws. At six poses per second the crab waves three times a second.

![A coral crab lifts its claws at the edge of the surf at sunset](assets/sideways.png)

```rustv playground id=claws
use lantern as art;
use std math;

const RATE = 6.0;

fn claws() -> result<list<art.Sprite>> {
    let pixels = art.pixel_art([
        ".00.0............0.00.......................",
        "022010.000..000.010220.......000..000.......",
        "02110.0333003330.01120......0333003330......",
        ".0110.0303003030.0110.......0303003030......",
        "..000.0333003330.000...00.0.0333003330.0.00.",
        "...1100000000000011...0220100000000000010220",
        "....01222111122210....0211012221111222101120",
        "....01111111111110.....01101111111111110110.",
        "..000110111111011000....000110111111011000..",
        ".010.011000000110.010...11.011000000110.11..",
        ".0..00111111111100..0.....00111111111100....",
        "...0100000000000010....00010000000000001000.",
        "...0..01..00..10..0....0....01..00..10....0.",
        ".....00........00............00....00.......",
    ], [0x59263f, 0xf05b40, 0xffad69, 0xfff6ce])?;
    art.sheet(art.sprite(pixels), 2, 1)
}

fn main() -> result<unit> {
    let poses = claws()?;
    art.sketch("The sideways shuffle", 180, 100, |page, e| {
        art.backdrop(page, 0xff9f7f, 0xffdb91)?;
        art.circle(page, 136.0, 19.0, 12.0, 0xfff5ba)?;
        art.gradient(page, 0.0, 18.0, 180, 45, 0x226d94, 0x61e9c9)?;
        for i in 0..16 {
            let x = math.from_int(i * 47 % 170);
            art.rect(page, x, 22.0 + math.from_int(i * 7 % 20), 9, 1, 0x7bf3db)?;
        }
        for i in 0..13 { art.circle(page, math.from_int(i * 16), 56.0, 13.0, 0xe3fff1)?; }
        for i in 0..13 { art.circle(page, math.from_int(i * 16), 61.0, 13.0, 0xffdb91)?; }
        art.rect(page, 0.0, 58.0, 180, 42, 0xffdb91)?;
        for i in 0..26 {
            let x = math.from_int(i * 67 % 180);
            art.rect(page, x, 55.0 + math.from_int(i * 13 % 45), 3, 2, 0xffbb72)?;
        }
        let x = if e.left { art.pointer(e).x } else { 90.0 + 44.0 * math.sin(e.elapsed * 1.7) };
        let pose = art.animate(poses, e.elapsed, RATE)?;
        art.rounded_rect(page, x - 30.0, 79.0, 60, 6, 3, 0xeaa15d)?;
        art.stamp(page, pose, x - 33.0, 41.0, 3)
    })
}
```

1. Open the sketch in the playground and choose **Sprites**. In **Pose 1 of 2**, draw a dot of color **3** on the left claw. Switch to **Pose 2 of 2** and leave it plain.
2. Select **Play poses** to see the dot flash. The speed selector changes only the preview. Choose **Apply & run**, then use **Tune** to change `RATE` to `2.0` for a slower wave in the game.
3. Try **Copy to pose 2** from the first pose. It replaces the second drawing, so the crab holds still. **Undo** brings the wave back. **Sheet PNG** saves both drawings side by side.

The sheet is 44 pixels wide. [`art.sheet`](api/lantern.md#choose-poses-from-a-sheet) cuts it into two columns and one row, so each pose is 22 × 14. It reads left to right, then top to bottom. Keep the literal `pixel_art` call and the `sheet` call together as in `claws` so the editor can find the poses. Cut the sheet once, then let `art.animate` choose a pose each frame using the time in seconds since the sketch began.

To draw your own pair, choose **+ New 8 × 8 · 2 poses**. Paint the first pose, copy it and change a few pixels in the second. Choose **Apply**. Replace `claws()?` in `main` with `tile()?` and use `art.stamp(page, pose, x - 20.0, 43.0, 5)` to keep the new drawing centered over the shadow.

## Keep a score between frames

Tap the canvas or press Space. Hold the button for a moment and watch the score. `left_pressed` and `art.pressed` count the first frame of a press.

```rustv playground id=tap-counter
use lantern as art;

fn main() -> result<unit> {
    let mut taps = 0;
    art.sketch("Count the taps", 192, 108, |page, e| {
        if e.left_pressed || art.pressed(e, "Space") { taps += 1; }
        art.clear(page, 0x222244);
        art.caption(page, 46.0, 2, f"TAPS {taps:02}", 0xffdf86)
    })
}
```

The [mutable callback](language.md#mutable-callbacks) remembers `taps` because the variable lives outside the drawing function. Move `let mut taps = 0;` inside the callback to see what happens. Starting a new run always resets the score.

For a game with several things to track, you can put them in a record. In [Pancake Club](../examples/lantern/stack.rv), `art.run` passes a `Cafe` record to the update function. Returning `ok(some(s))` supplies the next state. Returning `ok(none())` closes the game.

```sh
rustv1 new --lantern --template stack cafe
rustv1 run cafe
```

* The `cafe` function draws the room once. `art.freeze` saves those pixels as a reusable sprite.
* The `glide` function does the same three steps as the moving star. It folds time back and forth, softens the turn and chooses a horizontal position.
* `art.action(event, ["Space", "South", "Tap"])?.pressed` triggers one drop even if the player holds the button. During the fall the horizontal position stays fixed.
* A successful landing appends one number to `s.stack`. The drawing loop uses those positions and the score label uses `f"{count} / 5"`. A miss leaves the stack intact.
* `seq.try_map` turns the six pitches into sounds before play starts. The callback reads the same notes on every turn. Try changing `"pluck"` to `"bell"` or play quietly with `rustv1 run cafe -- --silent`.

Open **Replays** and play the example to see five catches. Pause mid-drop and advance one frame at a time. Try changing the tolerance of `23.0` in `update`. See which landing the [same recording](../examples/lantern/stack.json) misses first. To share your version, use [Download HTML](lantern-web.md#save-a-game-in-the-playground).

To show a timer in a sketch, draw `f"{event.elapsed:.2} s"` with `art.caption`. Use `f"{count:02}"` to keep the score two digits wide. See [Format a scoreboard](language.md#format-a-scoreboard) for a runnable example.

## Bring the harvest home

![Pip the red panda catches a golden pear under a string of paper lamps](assets/pearlight.png)

Open [Pearlight](index.html#play/pearlight). Tap, press Space or use the
bottom gamepad button. Drag the basket, tap a destination or steer with
Left and Right, A and D, the D-pad or the left stick. A pear bounces off
the edge of the grove, so watch where it will cross the rim. Let purple
thorns pass by. Use P, Start or the pause button to take a break.

Fill three baskets with three, four and five pears. Consecutive catches
earn 10, 20, 30 and then 40 points each. A miss or a thorn costs one of
three hearts and breaks the streak. A perfect harvest is worth 420 points.

Create an editable copy in the development SDK. The last command exports
the [recorded perfect run](../examples/lantern/pearlight.json) with the
game so you can watch it again offline.

```sh
rustv new --lantern --template pearlight --with-demo --with-tests orchard
rustv test orchard
rustv web --playground --replay orchard/demo.json orchard -o pearlight.html
```

Run `rustv play orchard` to [preview edits](lantern-web.md#preview-a-game-while-you-edit).
Add `--tests` to [check the harvest](lantern-web.md#check-the-harvest-in-pearlight) while you play.
In [the source](../examples/lantern/pearlight.rv), try these changes.

- Set `PACE` to `170.0`. How soon do you have to move to catch a pear on
  the far side? Restore it to `245.0` to follow the original recording.
- Find `art.move_rect` in `pick`. Change the last argument from `1.0` to
  `0.4`. Fruit now loses horizontal speed on a [bounce](api/lantern.md#slide-or-bounce-through-a-frame).
- Change the colors in `valley`. The game paints each new sky once, while
  a [scene transition](api/lantern.md#switch-scenes-during-a-fade) hides
  the switch. The [emitter](api/lantern.md#float-embers-over-a-campfire)
  keeps fireflies drifting over the grass.

The desktop game and standalone HTML can [keep a best score](api/storage.md#beat-a-high-score).
Playground runs and replays use temporary saves. A recording cannot
replace your personal best.

## Hide treasure on a map

[Paint Pocket Cove](index.html#play/api-lantern-paint-a-tile-map?tool=tiles)
or choose **Map a cove** in the [gallery](index.html#gallery). The chest
is visible while you paint. The game hides it beneath a patch of sand.

1. Choose **2 sand** and cover the chest. Choose **4 chest** and put it
   on the other island. Use **Undo** to take back an entire brush stroke.
2. Choose **Apply & run**. Hold down the pointer and dig where you hid
   the treasure. Pass the game to a friend to see who finds it first.
3. Open **Sprites** and select **chest**. Try adding a gem to the lid.
   Every treasure on the map uses the same picture.

Each row in [`art.tile_map`](api/lantern.md#paint-a-tile-map) is a
list of numbers. Zero is empty. Each other number picks a sprite from
`[wave, sand, palm, chest]`, starting at 1. To add scenery on top of
a map, paint a second map with empty spaces between the details, then
call `art.draw_map` for the ground and the details in that order.
[Tile editor controls](playground.md#paint-a-tile-map)

## Map a garden

![A bee follows the golden trail across the first garden](assets/honey-trail.png)

Open [Honey Trail](index.html#play/honey). The bee needs 14 steps to reach the first flower. Try to get there in 10. Tap a bush to remove it, or use Left and Right to select one and Space to trim it. Your next cut restores the previous bush. Press R to start the garden over. When the trail turns gold, watch the bee fly, then tap or press Space for the next garden.

```sh
rustv1 new --lantern --template honey trail
rustv1 run trail
```

Each garden fits in a list of 45 tiles. Find `hedge` in [the source](../examples/lantern/honey.rv) and move the first bush from `2` to `1`. The top row runs from 0 through 8. Tile `i` is in column `i % 9` and row `i / 9`. Leave tile 18 free for the bee and 26 for the flower. Does the [recorded solution](../examples/lantern/honey.json) still work?

* `pick` uses [art.tile_at](api/lantern.md#pick-and-paint-a-tile) to find the cell under the pointer. A tap outside the board gives `none()`.
* `chart` gives [art.routes_for](api/lantern.md#trace-a-walk-on-a-board) the board, the flower’s position and one rule. A tile blocks the bee when its value is `1`. Then `art.tile_path` returns the centers of the squares on the shortest walk. A walk through 11 squares takes 10 steps.
* `art.draw_tiles` paints the bushes and flower. `art.freeze` saves the board until the next cut. Each frame draws that sprite and moves the bee between two points using [tween.smooth](api/tween.md).

Try **Sprites** to change the bee, bloom or bush. Painting just one bush changes every garden.

## Paint connected tiles

Tap a tile to change its color. The paint spreads through touching tiles of the same color. Two tiles that meet only at a corner stay separate.

```rustv playground id=tile-paint
use lantern as art;
use std grid;

fn main() -> result<unit> {
    let mut board = grid.from_rows([
        [0, 0, 1, 2],
        [0, 1, 2, 2],
        [1, 1, 0, 0]
    ])?;
    let colors = [0xff9383, 0xffda73, 0x53e2d0];
    let tiles = art.tiles_for(board, art.Vec2(10.0, 10.0), 40, 40)?;
    art.sketch("Paint the tiles", 180, 160, |page, e| {
        if e.left_pressed && let some(tile) = art.pick_tile(tiles, board, art.pointer(e))
            && let some(painted) = grid.flood_fill(board, tile.x, tile.y, (tile.value + 1) % 3) {
            board = painted;
        }
        art.clear(page, 0x1a2249);
        art.draw_grid(page, tiles, board, |paper, tile| {
            let at = tile.origin;
            art.rounded_rect(paper, at.x + 2.0, at.y + 2.0, 36, 36, 8, colors[tile.value])
        })?;
        art.caption(page, 138.0, 1, "TAP TO PAINT", 0xfff1ca)
    })
}
```

The [grid](api/grid.md) stores the colors. The [tile layout](api/lantern.md#draw-and-pick-a-grid-of-values) connects them to the canvas. The [chain of checks](language.md#chain-conditions-with-let) skips the fill when you tap outside the board. Try to make all twelve tiles the same color in three taps. Then edit the three rows to make a new puzzle.

## Stamp a koi pond

![Two cream and orange koi face each other across a blue pond with Undo, Redo and Clear controls](assets/koi-prints.png)

Tap the left side of the pond to add a fish facing right. Tap the right side for its mirror image. Try a corner. Part of the fish disappears under the edge of the print.

Open **Sprites**, change the tail or add a spot and choose **Apply & run**. Both fish get your new markings. **Undo** (Z), **Redo** (Y) and **Clear** (C) work on the print. You can even undo a clear. Choose **Save PNG** to keep your favorite frame.

```rustv playground id=koi
use lantern as art;
use std grid;
use std history;
use std math;

fn press(grid.Grid<int> paper, grid.Grid<int> fish, i64 x, i64 y) -> result<grid.Grid<int>> {
    let half = option_ok_or(to_i64(fish.width / 2), "Too wide")?;
    let mid = option_ok_or(to_i64(fish.height / 2), "Too tall")?;
    grid.overlay(paper, x - half, y - mid, fish, |ink| (ink & 255) != 0)
}

fn main() -> result<unit> {
    let koi = art.pixel_art([
        "...............",
        ".......33......",
        ".32..222222....",
        ".132223322233..",
        "..122333222203.",
        ".1322332222221.",
        ".31..11121111..",
        "........331....",
        "..............."
    ], [0x142c42, 0xffb363, 0xfff4c9, 0xff6245])?;
    let pixels = art.pixel_grid(koi)?;
    let some(east) = grid.trim(pixels, |ink| (ink & 255) != 0) else { return err("Draw a fish"); };
    let west = grid.flipped(east, true, false)?;
    let paper = grid.generate(60, 30, |x, y| {
        if (x + y * y * 7) % 43 < 3 { 0x61c8bcff }
        else if (x / 3 + y * y) % 13 == 0 { 0x349e9fff }
        else if x + y * 4 < 70 { 0x167988ff } else { 0x15677dff }
    })?;
    let start = press(press(paper, east, 12i64, 8i64)?, west, 43i64, 19i64)?;
    let mut book = history.start(start, 20);
    let mut picture = art.grid_sprite(book.current)?;
    let lake = art.tiles_for(paper, art.Vec2(8.0, 8.0), 4, 4)?;
    let tools = art.TileGrid(art.Vec2(104.0, 132.0), 3, 1, 48, 24);
    art.sketch("Koi Prints", 256, 160, |page, e| {
        let p = art.pointer(e);
        let tap = if e.left_pressed { art.tile_at(tools, p) } else { none() };
        let button = if let some(cell) = tap { cell.x } else { 3 };
        let undo = button == 0 || art.pressed(e, "Z");
        let redo = button == 1 || art.pressed(e, "Y");
        let clear = button == 2 || art.pressed(e, "C");
        if undo || redo || clear || e.left_pressed {
            let before = book.current;
            if undo { book = history.undo(book); }
            else if redo { book = history.redo(book); }
            else if clear { book = history.record_if_changed(book, paper); }
            else if let some(at) = art.tile_at(lake, p)
                && let some(x) = to_i64(at.x) && let some(y) = to_i64(at.y) {
                let fish = if at.x < 30 { east } else { west };
                book = history.record_if_changed(book, press(before, fish, x, y)?);
            }
            if before != book.current { picture = art.grid_sprite(book.current)?; }
        }
        art.clear(page, 0xffecc0);
        art.stamp(page, picture, 8.0, 8.0, 4)?;
        art.text(page, 12.0, 137.0, 1, "KOI PRINTS", 0x212f4b)?;
        art.text(page, 12.0, 148.0, 1, "TAP THE WATER", 0xba432a)?;
        let ready = [history.can_undo(book), history.can_redo(book), true];
        for i, label in ["UNDO", "REDO", "CLEAR"] {
            let x = 105.0 + math.from_int(i * 48);
            let fill = if ready[i] { 0x212f4b } else { 0x786f72 };
            art.rounded_rect(page, x, 133.0, 46, 22, 5, fill)?;
            art.text(page, x + 9.0, 141.0, 1, label, 0xffecc0)?;
        }
        ok(())
    })
}
```

`art.pixel_grid` gives each pixel a cell. The last eight bits of a cell hold its opacity, so `(ink & 255) != 0` picks out the fish. [Trim and flip](api/lantern.md#make-a-pair-of-wings) the picture once. Each tap then [stamps a copy](api/grid.md#print-a-border-with-one-stamp) without covering the water between the fins. [History](api/history.md) keeps up to twenty edits. The sketch rebuilds its sprite only when the print changes.

## Bring a reef into tune

![Five coral jellyfish sing together beside four colored keys in Jelly Jam](assets/jelly-jam.png)

Open [Jelly Jam](index.html#play/jelly). The jellyfish wearing a crown leads the choir. Choose a note by tapping a jellyfish or one of the four keys. The whole choir changes color and picks up any matching neighbors. On the first reef, try **W**, **A**, then **S**. Press Space or tap to visit the next reef.

```sh
rustv1 new --lantern --template jelly choir
rustv1 web --playground choir -o choir.html
```

* Find `start` in [the source](../examples/lantern/jelly.rv). Each number stands for a note from 0 through 3. Change the middle row, then play the [original solution](../examples/lantern/jelly.json) in **Replays**.
* `grid.flood_fill` always starts at the crown at `(0, 0)`. After a move, `grid.region` finds everyone singing the new note.
* [history.record_if_changed](api/history.md) saves one turn for the entire choir. Repeat the same note for free, undo with Z and redo with Y. Press R to restart the reef.
* Try `"pluck"` for `VOICE` or change the pitches in `main`. The four keys also work with the four face buttons on a controller.

## Grow a tiny terrarium

![Three clusters of mint and orange cells inside a yellow pocket garden](assets/tiny-terrarium.png)

Open [Tiny Terrarium](index.html#play/terrarium). The three flowers return to their original shapes every three generations. Orange marks new growth. A faint square marks a cell that just vanished.

1. Tap **Clear**. Draw three touching squares in a horizontal row near the middle.
2. Choose **Step**. The outer squares disappear and two new ones appear above and below the middle. Step again to turn the column back into a row.
3. Tap **Back** to go back one generation. Tap **Grow** to watch the pattern blink. Try a two-by-two square in an empty garden. Can you predict which cells will survive?

You can also [play the recording](../examples/lantern/terrarium.json) from **Replays**. Press Space to play or pause, N to step, Z to undo and Y to redo. R scatters seeds and C clears the board.

```sh
rustv1 new --lantern --template terrarium --with-demo sprout
rustv1 web --playground --replay sprout/demo.json sprout -o sprout.html
```

In [the source](../examples/lantern/terrarium.rv), `grow` takes the old cell and a count of its eight neighbors. A cell grows with three neighbors or survives with two. Try changing `nearby == 3` to `nearby == 2` and drawing two cells side by side.

* [Count and combine](api/grid.md#update-a-whole-board-at-once) keeps the previous generation intact while every new cell gets its turn.
* [Draw a continuous path](api/grid.md#draw-a-continuous-path) connects the cells under your pointer. A whole stroke takes one [undo](api/history.md).
* [Recolor a butterfly](api/lantern.md#recolor-a-butterfly) shows how `art.palette_sprite` turns the numbers back into a picture.

## Send a mountain postcard

![Sunset over a lake, a lit tent by the pines and the number 0042](assets/pocket-peaks.png)

Open [Pocket Peaks](index.html#play/peaks). Tap twice for moonlight, then press Left to go back to dawn. R returns to sunset. You can also play the [recorded trip](../examples/lantern/peaks.json) in **Replays**.

The four digits on the card are its seed. Send a friend `0044` and they can start at your moonlit lake. In the playground, expand **Arguments & standard input**, type `0044` in **Command arguments** and press **Run**. On the desktop, pass the number after `--`. Preview uses the same argument, so you can save a postcard without opening a window.

```sh
rustv1 new --lantern --template peaks camp
rustv1 run camp -- 0044
rustv1 preview camp --frame 12 -o moon.png -- 0044
```

Try two edits in [the source](../examples/lantern/peaks.rv).

* **Pack the mountains closer together.** Find `rng.fractal_noise(seed, x / 31.0, 1.0, 4)` and change `31.0` to `14.0`. Across the same 256 columns you now cover more of the [noise field](api/random.md#grow-seamless-terrain).
* **Add a new constellation.** Change `0..80` to `0..100`. Each star gets two [numbered draws](api/random.md#replay-any-turn). The sun still uses draw 222, so it stays in place.

The mountains only change when you travel. `postcard` freezes them into one sprite and the campsite into a second, transparent sprite. `update` draws ripples between those layers. It can move the light on the water every frame without redrawing 256 columns of terrain.

## Jump to a firefly

![A frog in an orange scarf hops between lily pads under a crescent moon](assets/lily-lights.png)

Open [Lily Lights](index.html#play/lily). The frog starts in the middle. Tap the glowing lane, or press A for left, S for middle and D for right. Each firefly lights a star. Turn on sound to hear the five notes. Try choosing the next pad while the frog is still in the air.

```sh
rustv1 new --lantern --template lily pond
rustv1 check pond
rustv1 run pond
rustv1 run pond -- --silent
```

Follow one jump in [the program](../examples/lantern/lily.rv).

1. `choose` uses [rect_contains](api/lantern.md#pick-a-button-on-a-shared-edge) to give each pad a whole lane. A tap on the firefly works as well as a tap on its leaf.
2. `advance` starts with an upward speed of −390. Gravity adds 1,200 pixels per second to the downward speed each second. [tween.approach](api/tween.md#follow-a-moving-target) stops the horizontal movement at the center of the pad.
3. [sweep_rect](api/lantern.md#stop-a-sprite-at-a-thin-wall) looks for the first contact along the step. Even when the frog could move all the way through a pad in one frame, it lands on top.
4. When [circle_touches_rect](api/lantern.md#pick-a-button-on-a-shared-edge) detects a catch, the frog earns a star and plays a note.

Use **Sprites** to recolor the scarf. To write another tune, change the five note names in `song`. Try changing the five numbers in `path` to `[2, 2, 0, 1, 2]`. Which taps in the [original replay](../examples/lantern/lily.json) still catch a firefly?

## Aim a telescope

![A ringed orange moon, a blue ocean moon and a pink moon around a telescope crosshair](assets/moon-lens.png)

Open [Moon Lens](index.html#play/lens). Drag the orange moon from the
top left into the crosshair and tap **Zoom +**. When the first dot
lights up, look for Tide. The small gold dot beside the crosshair
points toward your next subject. Try the arrows and Space for Plum.
Press **R** to start another album.

```sh
rustv1 new --lantern --template lens sky
rustv1 check sky
rustv1 run sky
```

Open [the source](../examples/lantern/lens.rv) and follow the camera
through one frame.

1. `home` points the telescope at the middle of the map. Its
   [camera](api/lantern.md#keep-a-map-under-the-pointer) keeps that
   target at the center of the frame.
2. `aim` passes a drag in pixels to `pan_camera`. The button zooms around
   the crosshair. The wheel zooms around your pointer. Try each near the
   left edge of a moon. On a touchscreen, [pinch or turn the chart](api/lantern.md#pinch-and-turn-a-map)
   with two fingers.
3. `update` uses `screen_to_world` to find the point under the crosshair.
   When it comes within `MARGIN` world units of the right moon at high
   magnification, the camera takes a picture.
4. `paint` uses [draw_world](api/lantern.md#draw-a-sprite-through-a-camera)
   for each moon. It then draws the crosshair in frame coordinates, so
   you can move the map underneath it.

Use **Sprites** to give `plum` a new face. Open **Tune** and set
`MAGNIFY` to `3.0` to see the craters up close, or raise `MARGIN` to
make aiming easier. To watch a full playthrough, choose the example in
**Replays** or [open the input recording](../examples/lantern/lens.json).
