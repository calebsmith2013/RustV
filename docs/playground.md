# Browser playground

Open the [playground](index.html#play/hello), choose a lesson and press **Run**. Ctrl + Enter or Command + Enter also runs the program. Edit a value, inspect the output and solve the exercise. Reset restores the starter program and sample inputs. Download saves your edits as a `.rv` file or a project ZIP when there are attachments. Starter programs run when first opened. Shared drafts wait until you press Run.

For programs with sample output, expand **Original output** below the console. It shows what the starter program prints with its original inputs. Run your changes and compare the two results without resetting your work. When you open a worked example from the [API index](index.html#api), scroll below the editor for the explanation and any suggested changes.

## Trace a program

Open [Count with a loop](index.html#play/ranges) and choose **Trace**.
The playground runs the program once and stores a short history. The
highlight marks the statement about to run. Choose **Step** until you reach
`total += number;`. The first time, `total` is 0 and `number` is 1. Step
again and check how both values change. Use **Back** or drag the slider to
revisit a step. Reading earlier steps leaves program output and game state
untouched.

- **Step over** skips calls made by the selected statement. **Step** follows
  the call into its source file. **Step out** goes to the next recorded
  step in the caller. On the way back, look for **Function returned**.
- Place the caret on a source line and choose **To cursor** to find its next
  visit. Choose it again to follow the same line through a loop. The search
  wraps to the first visit. Click the file and line above the statement to
  return to that spot in the editor.
- Expand **Output so far** to read the console at the selected step. Expand
  **Run profile** to see the most frequently visited lines. Select a line
  to find its first recorded visit.

In a running Lantern game, **Trace** pauses play and collects the next frame.
**Next frame** advances once. **From start** restarts the program with a new
trace. Switch to **Canvas** and choose **Resume** to play again. Input
recordings continue to count frames while you step.

For a program or a selected test, **Record from cursor** starts a new
run. Place the caret on a statement, set **Visit** and choose **Record**.
For example, visit 900 can capture a loop iteration beyond the first
512 steps. The file and line must both match. Each statement on a line
counts as a visit, and returns from calls add no extra visits. If the
requested visit never occurs, the panel reports how many occurred.
The profile and console still cover the full run. **From start** resets
the recording to the first step.

The history includes up to 512 steps, with up to 16 visible variables per
step. Previews shorten large values and the history stops at a 384 KiB
snapshot budget. The profile keeps counting statements for the whole run
or frame, even after the history fills. A line can contain several
statements. The percentages measure the interpreter's work and allocation
limits. Each Lantern frame starts with fresh limits.

## Find a call while editing

Open [Star Spiral](index.html#play/stars) and type `art.st` on a new line inside the drawing function. The list comes from the offline reference. Select `art.star` with the arrow keys and Enter, or tap it. The editor inserts the parentheses, shows each argument and highlights the one you are entering. Escape closes the panel. Tab still moves between controls.

Choose **Calls** below the source or press Ctrl + Space to look up a name. Try typing `tween.smo` and choosing `tween.smooth`. A **+** means the editor will add the import shown with the signature. Existing aliases are reused. If you are passing a named function, as in `seq.map(names, text.lower)`, the editor leaves off the parentheses. To see the full example, follow the link below the signature. Your edits stay in this tab when you navigate back.

The editor also looks up functions and records in your own program. In [Pocket Peaks](index.html#play/peaks), put the caret inside a call to `postcard` and choose **Calls**. **Go to line** jumps to its definition. The matching parameter lights up as you type the arguments.

For record fields, try `event.` in the drawing function of
[Star Spiral](index.html#play/stars). Select `event.elapsed` to insert
the field, or follow **Read lantern.Input** to look up its type and the
other input fields. You can also follow nested fields. In
[Sky Parade](index.html#play/parade), try `glow.origin.` in `light` to
see the two coordinates.

The editor uses parameter types, simple assignments, loop items and
callback signatures to suggest fields while you type. A type annotation
like `let mut w: art.Window = art.window("Dusk", 256, 160);` makes the
type explicit. Only library calls available in the playground appear
in the list. The [API index](index.html#api) also includes native calls
and host tools.

## Work with multiple files

Open [Hello, RustV](index.html#play/hello). Choose **Files**, type `score.rv`
and choose **New source**. In the new tab, enter this function.

```rustv
fn score(int deliveries) -> int {
    return deliveries * 5;
}
```

Switch to `main.rv`, replace the program and press **Run**.

```rustv
fn main() {
    print(int_text(score(8)));
}
```

You should see `40`. Each file has its own imports. Functions, records
and constants can be used across files. An error link selects the
matching file and line. Use **Files** to rename or remove a file.

Choose **Download** to get the sources and attachments in one ZIP.
Use **Files → Open a RustV project ZIP** to restore the draft, or
extract it and run `rustv run` in the directory with the installed SDK.
The editor checks the downloaded ZIP before opening it. Review an imported
project before pressing **Run**.

## Run a downloaded project

Open **Run this project** below the editor. It looks up application calls
in the offline API index, skipping separate test files. Choose a call to open its
reference or choose a filename to select the first use. The list updates
when you edit a helper or open another project.

Try the [paper lantern](index.html#play/glow). Use **Download** to save
`main.rv` in a new folder. In that folder, run these commands with the
portable SDK and its [offline manual](lantern-web.md#preview-a-game-while-you-edit).

```sh
rustv check
rustv play
```

The second command opens a local browser preview. Edit the downloaded
file, save it, and watch the game reload. Press Ctrl+C to stop the server.
A [native window](lantern.md#build-the-development-sdk) needs the Lantern
SDK. You can also run the game here and choose **HTML** to share one
offline page.

When a project includes a native call or package import, the panel lists
those requirements first. It points to the SDK, package or host you need.
Download all the files and extract the ZIP before running commands. For a
[function exercise](#practice-with-function-checks), use **Project with tests**.

The list includes calls in functions you never run. It can miss calls in
unfinished code. Use **Run** to check the browser behavior and `rustv check`
to check a native project.

## Run project tests

To try a game, open [Pearlight](index.html#play/pearlight). In **Project tests**,
choose **Add sample tests**. This adds two editable tabs and keeps your
changes to `main.rv`. Choose **Run tests** to see both cases pass.

Open `harvest_test.rv`, change `12` to `11` and run the tests again.
Choose the failed assertion to see its source, or **Trace** to follow the
calls to `quota`. Restore `12` before your next run. **Download** saves the
game and tests in a project ZIP. The HTML game leaves test files out.

Every [Lantern starter](index.html#gallery) offers the same samples you get
with [`rustv new --lantern --with-tests`](lantern-web.md#test-movement-while-the-game-runs).
Use **Undo** immediately after adding them to return to your draft. A
conflicting filename leaves the whole draft unchanged.

Open [Test a station sign](index.html#play/test-a-sign). **Run** prints
`HELLO`. Choose **Run tests** below the editor. The byte count passes,
but the sign is missing an exclamation mark.

1. Choose the filename beside `test_greeting` to reach the failing
   assertion. Choose **Trace** on that row to follow just that test.
2. In `sign`, change the return line to `return text.upper(word) + "!";`.
   Keep the [fixture](api/test.md#read-a-fixture) unchanged.
3. Choose **Run tests** again. Both tests should pass. Press **Run** to
   see `HELLO!` and finish the lesson.

Add a function named `test_` followed by a description in any source tab.
Use no parameters or type parameters. Tests run by name in separate
environments with empty input and arguments. They skip `main`, so a
library can run tests too. Put shared input under `tests/fixtures/`.
The console reports the whole run. Each row shows a short preview of
that test’s output and any error. Editing a file clears the results.

To keep an unfinished test separate from your program, add `tests/sign.rv`
under **Files**. You can also use `sign_test.rv` or `sign.test.rv` beside
`main.rv`. **Run tests** includes those files. **Run** and HTML exports
skip them. The project ZIP keeps all the files, and `rustv test` discovers
the tests after extraction. If an older project used one of these names
for a helper called by `main`, move the helper into a regular file such
as `sign.rv`.

Return `unit`, `true`, `0` or a successful `result<unit>` or `result<int>`
with the same values to pass. Failed assertions, `false`, nonzero exit
codes and errors fail that test. The next case still runs. For more
than 64 tests, native calls or a suite longer than ten seconds, download
the project and use [`rustv test`](toolchain.md#run-tests-and-benchmarks).

## Fix a spelling mistake

In [Star Spiral](index.html#play/stars), try changing `art.star` to `art.stra` and press **Run**. The console points to the call. Choose **Use art.star** to repair that name, then run again. The editor keeps your `art` alias. You can undo a correction like any other edit.

If a field name is misspelled, the playground checks the other fields
on that record. For example, typing `event.elasped` in a sketch offers
**Use elapsed**. This changes only the field name.

If you forgot an import, the console can offer to add it. The new line goes below any opening comments. Editing the program clears an old suggestion. When two names are equally close, use **Go to line** and choose a name from **Calls**.

## Tune a program

Open [Star Spiral](index.html#play/stars) and choose **Tune** below the code.
Increase `TIPS` from 5 to 7, pick a color for `SKY_TOP`, then choose **Apply
& run**. Try a negative `SPEED` to spin the other way. In
[Lily Lights](index.html#play/lily), try `JUMP` at `-420.0` to give the frog
more time in the air.

**Apply** updates the source and selects the first value you changed.
**Undo** restores the previous draft. **Cancel** leaves the source alone.
Downloads include the values you see in the editor.

Tune appears for [constants](language.md#name-a-constant) set directly to
decimal numbers, booleans, simple one-line text or six-digit hex colors.
The plus and minus buttons change the last written decimal digit. For
example, `0.85` steps by `0.01`. Values calculated from other constants
update when you run. Edit those formulas in the code.

## Paint a tile map

[Open Tiles in Pocket Cove](index.html#play/api-lantern-paint-a-tile-map?tool=tiles)
and [hide a treasure](lantern-sketch.md#hide-treasure-on-a-map).
Choose a brush and drag to paint. **Fill** spreads across matching tiles
that share an edge. **Erase** leaves the background visible. **Grid**
only changes the preview. On the keyboard, move with the arrow keys,
choose tiles with 1–9, paint with Space and erase with Delete. Press
Ctrl or Command + Z to undo and add Shift to redo.

**Tiles** reads calls to [`lantern.tile_map`](api/lantern.md#paint-a-tile-map)
in the active file. Give it a list of up to 16 sprite names and a rectangle
of literal numbers up to 64 columns by 64 rows. A local declaration like
`let grass = art.sprite(art.pixel_art(["0"], [0x88c870])?);` gives
the brush a picture. Computed sprites appear as numbers until you run.
Choose **PNG** to save a transparent map with the tile sizes in your
source. This needs literal dimensions and pictures. Each side can be up to
4,096 pixels and the whole image up to 4,194,304 pixels.

Use the menu above the grid to switch maps or start a new one. **Apply**
updates changed IDs in the current file, preserving comments. A new map
adds a helper such as `landscape()`. With `use lantern as art;`, draw it
by adding `art.draw_map(page, landscape()?)?;` after clearing the frame.
For a game, build the map once and keep it in your state.

### Edit an embedded level

Keep a level in a UTF-8 JSON file such as `levels/reef.json`. A small
example is `[[1, 1, 0], [0, 2, 1]]`. Attach it in **Files** next to the
source that loads it. Use `use std json;` and `use lantern as art;`.
Give `tile_map` its own named rows so the editor can find the file.

```rustv
let reef: list<list<int>> = json.decode(embed_text("levels/reef.json"))?;
let coast = art.tile_map(art.Vec2(0.0, 0.0), 16, 16, [grass, sand], reef)?;
```

Open **Tiles** and select the filename. **Apply** updates just the
numbers you changed. The project keeps the same source, line breaks and
spacing. **Undo** in the playground restores the old file. **Download**
saves the updated level in the ZIP with your program.

The editor recognizes the immutable declaration above with a literal
relative path ending in `.json`. Keep all rows the same size. Write tile
IDs as nonnegative whole numbers, with zero for air and one through the
number of sprites for tiles. The same 64 by 64 limit applies.

## Compose a tune

Open [Moon Garden](index.html#play/garden), choose **Melody** and add
a note above the green one in the first column. Choose **Loop** and
press **Play** to hear the new chord. [Paint a melody](lantern-music.md#paint-a-melody)
shows how to change instruments, save a WAV and put the music back in
your game. Try [Wind Chimes](lantern-music.md#light-the-notes-as-they-play)
to see the notes you play.

## Practice with function checks

Start with [ferry tickets](index.html#play/fares). Change `fare` so a
four-year-old rides for free. Choose **Check answers** to see which
ages still get the wrong price. Each case calls your function with
fresh input. Printing the right number in `main` will not solve the
other cases.

Choose **Trace** beside `fare(65)` to inspect that call one step at
a time. **Show a hint** offers a starting point. Once all cases pass,
the lesson gets a check mark in this browser. An edit clears the results
until your next run. The check mark records your earlier success.

Choose **Project with tests** for a ZIP of your current source, files and
the same calls in a `tests/` folder. Extract it and run
[`rustv test`](toolchain.md#run-tests-and-benchmarks) from that folder’s
parent with the portable SDK. Try changing a return value and running
the tests again.

You can also reopen the ZIP in **Files** and choose
[**Run tests**](#run-project-tests). Edit the cases in `tests/` to try
your own inputs. **Project with tests** keeps those edits. **Check answers**
continues to use the lesson’s original cases.

To start from a fresh copy at the terminal, use
[`rustv new --exercise fares tickets`](toolchain.md#start-a-practice-project).
The terminal and playground use the same cases. Choose **Project with tests**
to take your own edits with you.

## Follow the lessons

| Lesson | Practice |
| --- | --- |
| [Your first program](index.html#play/hello) | Bind and print text. |
| [Build a station sign](index.html#play/sign) | Join two pieces of text with `+` and extend a mutable label with `+=`. |
| [Count with a loop](index.html#play/ranges) | Choose inclusive and exclusive bounds. |
| [Choose a branch](index.html#play/choices) | Return an if expression. |
| [Make a record](index.html#play/records) | Update a copy of a field. |
| [Work with lists](index.html#play/collections) | Append, sort and slice. |
| [Explore Unicode text](index.html#play/unicode) | Compare byte positions and characters. |
| [Read arguments](index.html#play/args) | Parse native paths and match literal values. |
| [Process standard input](index.html#play/stdin) | Count non-empty lines. |
| [Handle a failure](index.html#play/errors) | Match a recoverable parse error. |
| [Welcome a second player](index.html#play/guest) | Call a fallback only when a name is missing or empty. |
| [Match an enum](index.html#play/enums) | Construct and unpack variants. |
| [Test a station sign](index.html#play/test-a-sign) | Read a fixture as text and as bytes. |
| [Track unique stations](index.html#play/ordered-sets) | Find missing names with set difference. |
| [Check a reading](index.html#play/readings) | Match a range inside an optional record field. |
| [Report missing stations](index.html#play/station-report) | Filter readings and count stations with named callbacks. |
| [Compare sensor peaks](index.html#play/sensor-peaks) | Find the highest of three readings with a generic method and fixed-size arrays. |
| [Score the team](index.html#play/podium) | Use one generic function to collect names and scores, then award bonus points. |
| [Encode bytes](index.html#play/bytes) | Convert buffers to and from hex. |
| [Time a recording across midnight](index.html#play/midnight) | Convert a sample counter to a UTC finish time on leap day. |
| [Reopen a print order](index.html#play/drafts) | Restore undo history and settle a disagreement between two editors. |
| [Save a checkpoint](index.html#play/checkpoint) | Write a seven-byte save file, read it back and download it. |
| [Read bit fields](index.html#play/masks) | Extract fields with shifts and masks. |
| [Build a word counter](index.html#play/words) | Use an ordered map and write CSV. |
| [Catch up on a shared palette](index.html#play/room-pages) | Read a page, acknowledge it and retrieve the next colors. |
| [Move a point](index.html#play/motion) | Add and scale Lantern vectors. |
| [Paint with Lantern](index.html#play/draw) | Draw a skyline and inspect its pixels. |
| [Weave a tile](index.html#play/loom) | Generate a texture with a color callback and repeat it with Lantern. |
| [Hash in two parts](index.html#play/checksum) | Combine byte buffers in a BLAKE3 state. |
| [Design a CLI](index.html#play/flags) | Parse a bounded option and a positional argument. |
| [Replace named captures](index.html#play/captures) | Reuse a captured number in replacement text. |
| [Total a CSV column](index.html#play/csv) | Read quoted fields and sum a column. |
| [Read a JSON pointer](index.html#play/json) | Retrieve a 64-bit identifier without rounding. |
| [Edit TOML in place](index.html#play/config) | Keep comments while changing a value. |
| [Scan your drawing](index.html#play/symbol) | Paint a QR sprite and read the snapshot. |
| [Signal Reef](index.html#play/reef) | Correct a video receiver that swapped two color channels. |
| [Salt Flats](index.html#play/salt) | Compare a four-byte sunset with the same postcard stored in one or two bytes per pixel. |
| [Lightkeeper](index.html#play/lightkeeper) | Paint a lighthouse and switch the way its beam mixes with the sky. |
| [Combine match arms](index.html#play/guards) | Select among several patterns and apply a guard. |
| [Derive a stable UUID](index.html#play/names) | Use a namespace and name, then choose a representation. |
| [Choose how to encode missing fields](index.html#play/sparse) | Define a sparse JSON record. |
| [Check color contrast](index.html#play/contrast) | Select a readable label and calculate a contrast ratio. |
| [Compare gradients](index.html#play/swatches) | Draw three interpolations and inspect their colors. |
| [Order signed changes](index.html#play/changes) | Sort and compare signed integers. |
| [Read a quoted field](index.html#play/csv-columns) | Select one column of CSV records. |
| [Compare mean and median](index.html#play/measurements) | Find how one reading changes the average. |
| [Turn usage text into a parser](index.html#play/docopt) | Describe the grammar of a command. |
| [Project a 3D grid](index.html#play/perspective) | Move a camera above a road. |
| [Pick the first available route](index.html#play/route) | Branch with conditional expressions. |
| [Fly a paper lantern](index.html#play/glow) | Drive a game loop with input and elapsed time. |
| [Build a pocket instrument](index.html#play/bells) | Play tones and animate the bells. |
| [Animate a butterfly](index.html#play/flutter) | Draw two poses and time an animation. |
| [Light up Firefly Cove](index.html#play/cove) | Collect sparks and return to the lighthouse. |
| [Pause the clock in Tea Break](index.html#play/tea) | Brew three cups while keeping the game clock still when you switch tabs. |
| [Aurora Post](index.html#play/aurora) | Restore a mountain scene by swapping strips of a BMP with RustV-SDL. |
| [Pocket Pixels](index.html#play/pocket) | Draw a tile, undo a stroke, change the palette and export RustV code for your game. |
| [Recolor a kingfisher](index.html#play/kingfisher) | Match a palette and enlarge pixel art with RustV-SDL. |
| [Cut a sample in Loop Lab](index.html#play/loop) | Drag across a waveform, hear a loop and save a WAV file. |
| [Compose in Moon Garden](index.html#play/garden) | Plant notes in a looping eight-beat sequencer. |
| [Send a sound across the harbor](index.html#play/harbor) | Resample the ferry horn in blocks, switch speakers and save a stereo WAV. |
| [Take the Star Ferry](index.html#play/ferry) | Bring a PNG, a sound and a sign along for the ride. |
| [Catch five rings in Sunskip](index.html#play/sunskip) | Rebind a jump and match the prompt to your gamepad. |
| [Bring home the harvest in Pearlight](index.html#play/pearlight) | Follow a pear through a bounce, then change Pip's speed. |
| [Ride the Night Line](index.html#play/night) | Switch between two cables, collect stars and change the route by moving the curve handles. |
| [Raise the wind in Sky Carp](index.html#play/carp) | Animate a mesh and turn on the seams to see how the texture moves. |
| [Deliver letters in Air Mail](index.html#play/mail) | Fly between three islands. Turn a sprite toward a waypoint and spin the windmill. |
| [Spin a star spiral](index.html#play/stars) | Make a live sketch from one drawing function. |
| [Serve a stack in Pancake Club](index.html#play/stack) | Time a drop, keep score and ease a sprite into place. |
| [Find a shortcut in Honey Trail](index.html#play/honey) | Pick a tile, change the map and follow the shortest route. |
| [Send a postcard from Pocket Peaks](index.html#play/peaks) | Recreate a mountain lake from a four-digit seed. |
| [Share a light show in Sky Parade](index.html#play/parade) | Draw with colored particles, then trade short codes to replay the show. |
| [Bring a reef into tune in Jelly Jam](index.html#play/jelly) | Use a grid, flood fill and undo to solve a musical puzzle. |
| [Grow a pattern in Tiny Terrarium](index.html#play/terrarium) | Draw a row of cells, then run the same rule on every tile at once. |
| [Hop across the pond in Lily Lights](index.html#play/lily) | Move a frog in an arc and catch fireflies to play a tune. |
| [Take three photos in Moon Lens](index.html#play/lens) | Pan a telescope and zoom in on a moon. |
| [Shape Rose Window](index.html#play/rose) | Drag a petal, pinch to zoom and twist to turn. Try pen pressure in the example replay. |
| [Price a ferry ticket](index.html#play/fares) | Check a price at the boundaries of three age groups. |
| [Address a postcard](index.html#play/mail-tag) | Preserve Unicode names and handle blank input. |
| [Load the mail boat](index.html#play/parcels) | Break out of a loop when the next package will not fit. |
| [Collect island stamps](index.html#play/stamp-book) | Build a list in first-visit order with an ordered set. |
| [Read a string of lights](index.html#play/lights) | Track the longest run of true values. |
| [Sweep the lighthouse beam](index.html#play/beacon) | Turn a clock tick into a reflected animation frame. |

## Save the picture

Open [Weave a tile](index.html#play/loom), change `ember` to `lagoon` in the call to `lantern.pattern` and choose **Run**. In the Canvas tab, **Save PNG** saves the original pixels including transparency. **HTML** saves a [standalone drawing](lantern-web.md#share-a-drawing) with your RustV source, attachments, arguments and standard input. Review them before sharing the file. Edits hide the export buttons until you run the program again.

## Play a Lantern game

Each gallery lesson has **Start a local project with rustv1** below the
exercise. Copy both terminal commands to create a fresh project and its
playable HTML file. To keep the changes you made in the editor, choose
**Download** above the source.

On a phone, a live lesson opens with the game above its code. Tap
**Edit code** below the canvas, change a value, then tap **Run** to
return to the game. Shared links and edited drafts open on the source
so you can read them before running anything.

[Draw a live sketch](lantern-sketch.md) with one function or open **Sprites** below the source to [paint a character](lantern-sketch.md#paint-the-kitten). Choose a color, drag to draw and select **Apply & run** to see your edits in the game.

To [animate a crab](lantern-sketch.md#animate-a-pair-of-claws), change one pose in **Sprites** and use **Play poses** to watch it wave. Try **+ New 16 × 16 · 4 poses** for a walk cycle. Each pose has its own pixels and all four share a palette.

Start with the [Lantern gallery](index.html#gallery). Choose **First sketches** for short programs, or browse **Games**, **Art** and **Music**. Use the arrow keys to switch groups. Open a project to play beside its source. Press **Run** after editing. Use **Reset** to reload the original lesson.

Click or tap the canvas. Use the keys named in the lesson, drag with a finger or try a controller with a standard browser mapping. The canvas reads input when focused. Tab moves focus back to the page. Sound starts muted. Select **Enable sound** to hear notes, chords, clips and sound effects in your browser. See [Music with Lantern](lantern-music.md) to write a score.

**Pause** holds the current state. **Step one frame** advances one update while paused. **Restart** runs the editor contents again from the beginning. **Enlarge canvas** gives the game more space. Press Escape to return to the editor. Navigating away or editing the program stops the game. Switching to Console or Rust pauses updates until you return. With reduced motion enabled, games begin paused.

Choose **Save PNG** under a canvas to keep a still drawing or the current
game frame. For a precise moment, pause the game and step one frame at a
time. The file uses the drawing’s original pixel dimensions, even when
the canvas is enlarged. You can save a frame from an exported HTML game
while offline, too.

Use **Replays** to [record input or watch a saved playthrough](lantern.md#record-and-replay-a-game).
Start with [Moon Lens](index.html#play/lens) to see three ways to move the camera.
[Lily Lights](index.html#play/lily), [Pocket Peaks](index.html#play/peaks), [Sky Parade](index.html#play/parade),
[Jelly Jam](index.html#play/jelly), [Tiny Terrarium](index.html#play/terrarium),
[Honey Trail](index.html#play/honey), [Pancake Club](index.html#play/stack),
[Firefly Cove](index.html#play/cove), [Sunskip](index.html#play/sunskip), [Pearlight](index.html#play/pearlight),
[Air Mail](index.html#play/mail), [Night Line](index.html#play/night)
and [Rose Window](index.html#play/rose) also include an example you can download and run in the native SDK.

After running a game, choose **HTML** beside Replays, edit the control instructions and select **Download HTML**. Open the saved file in a browser to play offline. It contains the source, attachments, arguments and standard input. Review those fields before passing it along. Choose **My recording** only if you also want to [share your playthrough](lantern-web.md#save-a-game-in-the-playground), including keys and typed text.

For a sketch, return `lantern.sketch("My sketch", 256, 144, draw)` from `main`. The drawing function receives a frame and an input snapshot. Use `event.elapsed` to animate it. An inline callback can [keep score](lantern-sketch.md#keep-a-score-between-frames) in a local variable. To pass around a game state, return `lantern.run(window, state, update)`. The callback takes the frame, input and state, then returns `ok(some(next))`, `ok(none())` or an error. The browser limits presentation to 60 frames per second. For a native window or a reproducible PNG of frame 17, download the source and use the [Lantern SDK](lantern.md#start-a-game).

## Save a console program

After a successful run with text output, choose **HTML** in the console,
then **Download HTML**. The page contains the program, attached application
files, command arguments and standard input. Review these before sharing it.
Tests stay in the project. Open the file offline, edit individual arguments
or paste input, then choose **Run** or press Ctrl+Enter or Command+Enter.
**Stop** ends the current run. **Save RustV source** or **Save RustV project**
recovers the source from this export. See [console exports](cli.md#export-a-console-program)
for target requirements and limits.

## Save bytes from a program

Run `fn main() { write_bytes("palette.bin", hex"fc6c6598dde6"); }`. Choose **Save palette.bin** below the output to download the six bytes. The same call works for a PNG, a WAV recording or a custom file. In the [clip example](lantern-music.md#trim-a-clip) add `write_bytes("bell.wav", file);` after preparing the WAV.

The browser offers the most recent file. A new write replaces the offer. Editing the program or starting another run clears it. The button uses the last part of the filename and adds `.bin` for unrecognized formats. The program cannot choose a folder or start a download on its own. The editor and HTML games saved from it allow 128 KiB per file. A [compiled web game](lantern-web.md#what-runs-in-a-compiled-game) can offer up to 8 MiB.

On desktop, `write_bytes(path, data)` writes to the named path immediately and replaces an existing file. In a game, put the call behind an explicit input such as a Save button.

## Use project files

[Open Star Ferry](index.html#play/ferry) and select **Files** under the editor. Edit the greeting, listen to the WAV or replace the PNG. Choose **Download** to save the entire project. Later, use **Files → Open a RustV project ZIP** to load it in a fresh draft. See [art and project files](lantern-assets.md) for portable paths and file limits.

## Pass input

Separate command arguments with spaces. Quote an argument containing spaces, such as `"pear apple pear"`. The editor does not invoke a shell. Paste any input lines into **Standard input**. The last line may end at EOF with no newline. Standard error and the exit status appear beside ordinary output.

## Understand the browser target

In the [API index](index.html#api), select **Playground only** to show the calls that run here. Try `takes:hash.Blake3` to find calls that accept a hasher.

The worker runs RustV's scanner, type syntax, expression lowering and scope checks in WebAssembly. The **Rust** view shows the generated module. A bounded interpreter executes the supported operations. Native builds add backend type, trait and exhaustiveness checks. A browser run cannot guarantee that a program will pass all native checks.

Try [sensor peaks](index.html#play/sensor-peaks) for [fixed-size arrays](language.md#fixed-size-arrays), integer widths and inherent methods in a generic `impl`. The compiler checks the array lengths. The interpreter evaluates the receiver once and keeps each invocation’s type arguments separate. Try storing a [function value](language.md#function-values) with `let count = array_len::<i16, 3>;` and then calling `count(batch.readings)` on a freezer batch. For user-defined trait implementations, use a compiled target.

The interpreter runs functions, loops, records, enum variants, nested patterns, lists, ordered sets and maps, byte buffers, paths, options and results. Try a [short module name](language.md#short-module-names), put a score in [formatted text](language.md#put-values-into-text) or create a board with `let mut tiles = [0; 48];`. You can change one cell with `tiles[3] = 2;` and group the cells into rows with `seq.chunks(tiles, 8)?`. See [sequence operations](api/seq.md) for more examples.

The worker runs the SDK's argument parser, BLAKE3 implementation, TOML editor, color conversions, QR reader and bitmap operations compiled for WebAssembly. It uses the same libraries as native RustV for regex, CSV and JSON. Browser images support PNG, BMP and QOI. Snapshots and image transformations are limited to 512 pixels per side.

Draw vectors, pixels, gradients, rectangles, lines, circles, sprites, [stars](index.html#play/stars) and filled polygons in the browser. Use [tween](api/tween.md) to move them over time. All four [Lantern fonts](lantern.md#text-styles) support measurement, alignment, wrapping and shadows. Web Audio plays synthesized music, WAV and PCM clips. The native SDK adds fullscreen windows, mouse capture, haptics and the full rendering backend. Use the API filter to check a specific function.

For a still picture, the preview shows the frame you last drew on successfully. You can paint a small tile, [turn it into a sprite](api/lantern.md#turn-a-pixel-grid-into-a-sprite) and stamp it on a larger frame. Reading a pixel or taking a snapshot of the tile keeps the larger picture visible. A live game always shows its window.

The browser compiles the WebAssembly module once. A worker runs each program with a fresh interpreter, WebAssembly memory and SDK handle table. Switching lessons drops the old program's output. Stop discards the current session. A live game gets a fresh operation budget for each frame. Retained game state counts against the 8 MiB allocation budget on the next update.

When building a long list, use `push` or `list_extend` on a local variable. Appending in a loop reuses storage. Saving a copy or iterating over the list preserves that snapshot. For example, appending a point inside a `for` loop over the same list leaves the number of iterations unchanged. The collection limit is 16,384 items. Send [drawing batches](sdl.md#paint-a-surface) in groups of up to 4,096.

The editor allows 32 KiB per source file and 128 KiB of source in total. The worker allows up to ten seconds for startup and three seconds for each following frame. Programs have an operation budget, a call depth limit of 96 and a combined output budget of 65,536 characters. The WebAssembly instance can use up to 64 MiB and hold at most 4,096 SDK objects. The preview has at most 524,288 pixels and 1,024 per side. The worker has no RustV APIs for network requests, system files, native imports, shell commands or background tasks. Use the [native SDK](getting-started.md) for those capabilities.

For a background, draw on a frame once and call `lantern.freeze(frame)?`. This copies the colors into a sprite that you can reuse even after clearing the frame. The sprite and its rotated bounds use the preview limit. Use `lantern.snapshot(frame)?` for an editable image up to 512 pixels per side. Both calls make independent copies.

## Keep a copy

[Saved progress](api/storage.md) lives in memory while you edit. Each run starts fresh. A downloaded standalone game can keep its own settings and scores in your browser. Its HTML file contains the program and its assets. Saved values stay in the browser.

The site stores lesson completion and appearance preferences in this browser when storage is available. Use **Download** to keep your source and files. Custom attachments stay out of **Share** links. A **Share** link includes the editor contents and inputs in its URL fragment. Treat that link as a copy of the program. Keep sensitive information out of shared links.
