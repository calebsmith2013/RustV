# Lantern for the web

Turn a drawing or a [Lantern game](lantern.md#start-a-game) into a single HTML file. Open it in a modern browser, even offline. A drawing comes with a PNG download. Games include controls, a replay reader and sound.

To enable compiled exports with a portable kit, [add its Lantern component](portable-sdk.md#add-lantern-to-a-release-kit). Use `rustv package --compiled PROJECT` to build the entire game as a single page.

[Play Aurora Post](index.html#play/aurora) to try a bitmap puzzle with a recorded solution. To compile it from the SDK root with its picture embedded, run the following command.

```sh
./rustv1 web docs/tutorials/aurora_post.rv -o postcard.html
```

For a demonstration that solves the puzzle on its own, add `--replay docs/tutorials/aurora_post.json` before `-o`.

![A kingfisher on a branch above a pond at sunset](assets/kingfisher.png)

[Try Kingfisher Pond](index.html#play/kingfisher). Tap the picture or press Space to change its colors. The bird uses the same [RustV-SDL palette and scaling code](sdl.md#recolor-a-sprite) in the playground, the compiled web game and the native window.

## Preview a game while you edit

The RustV 0.0.8 portable SDK can play a game in a local browser using its copy of the manual. From a checkout, run `make compiler docs` and add the absolute path to `build/` to PATH.

```sh
rustv new --lantern mygame
cd mygame
rustv play
```

Fly the paper lantern with the arrow keys. In `main.rv`, change `let speed = 80;` to `let speed = 150;` and save. The preview restarts with the new speed. A failed build leaves the previous page running and shows the compiler message above it. Correct the error and save again.

**Inspect** shows the intervals between displayed game frames, including the average and the slowest of the last 120 samples. An interval of 16.7 ms corresponds to about 60 frames per second. The graph caps the display at 100 ms and skips gaps of a second or longer. Move the pointer over the game to read pixel coordinates and RGB color. You can pause the player and advance one frame at a time.

The server listens on the local machine. By default it serves the preview controls, game page and build status. `rustv play --no-open` prints the address without launching a browser. Choose a specific port with `--port 8000` or change the default 300 ms polling interval with `--interval 500`. Press Ctrl+C in the terminal to stop. Use `rustv play --once` to open one offline page without a server.

To share the game, run `rustv package`. Open `.rustv/dist/mygame.html` offline, or use `rustv package -o lantern.html` for another filename. This single HTML page includes RustV source and embedded assets. Use `--controls "Arrow keys to fly"` to give players a hint. A recording is included only when you pass `--replay FILE`. Review its inputs before sharing.

With the compiled web target, use `rustv play --compiled` or `rustv package --compiled` for WebAssembly. With a native engine installation, `rustv play --native` runs the application once and `rustv package --native` builds an optimized host executable. The native executable may need system libraries on the destination machine.

### Test movement while the game runs

Stop the preview with Ctrl+C. From `mygame`, start it again with `rustv play --tests`. This mode runs the game and your [project tests](toolchain.md#run-tests-and-benchmarks) in separate browser workers. The portable SDK and matching offline manual are enough.

1. If you created the project with `--with-tests`, open `flight_test.rv`. Otherwise, choose **Add a test** and **Save flight_test.rv**. Put the download beside `main.rv`. Leave the game running.
2. Look for **1 passed**. The test moves a lantern six pixels toward a point four pixels away. It should stop at the target.
3. In `flight_test.rv`, change `test.close(next.x, 4.0, 0.001)` to `test.close(next.x, 6.0, 0.001)`. Save. The panel opens at the failed assertion with its file, line and column. Restore `4.0` and watch it pass.

Choose the count to show or hide results. **Run again** repeats the suite. Editing separate test files, their embedded assets or their fixtures keeps the current round running. Editing game code or art reloads the game and runs the suite against the new build.

Put extra cases in `*_test.rv` or `*.test.rv` beside the entry point, or in `tests/*.rv`. Use literal names like `test.fixture("level.txt")` to include a file from `tests/fixtures/`. The preview serves only the selected test inputs on a local route. A regular `rustv play` session disables this route. Separate test files and their assets stay out of `rustv package` unless you explicitly include them as game inputs.

Test game logic without opening a second window. The browser supports up to 64 cases in ten seconds, subject to the [playground limits](playground.md#run-project-tests). Use `rustv watch test` with the native SDK for larger suites, dynamically named fixtures or native calls. `--tests` requires a live playground preview. It cannot be combined with `--compiled`, `--native` or `--once`.

### Check the harvest in Pearlight

How many pears does Pip need to finish [Pearlight](lantern-sketch.md#bring-the-harvest-home)? Try [the exercise in your browser](playground.md#run-project-tests) with **Add sample tests**. To follow along in a terminal, stop the preview, return to the folder that contains `mygame` and create the orchard.

```sh
rustv new --lantern --template pearlight --with-demo --with-tests orchard
rustv test orchard
rustv play orchard --tests
```

Look for **2 passed**. The project includes `flight_test.rv` and `harvest_test.rv`. Open the second file. The game's `quota` function takes a grove number starting at zero. This test checks the total for all three groves.

```rustv
use std test;

fn test_harvest() {
    test.equal(quota(0) + quota(1) + quota(2), 12);
}
```

![The live preview shows two passing tests above the Pearlight title screen](assets/lantern-tests.png)

Start a round. Change `12` to `11` in the test and save. The panel points to `harvest_test.rv:4:5`. Restore `12` and save again. Both tests pass and you keep playing the same round.

From the folder that contains `orchard`, run `rustv test orchard --filter harvest` to check only the harvest. The portable SDK runs the game's rules without opening a window or calling `main`. A test that reaches an engine call such as `lantern.frame` fails by name and the remaining cases still run. Use the [Lantern SDK](lantern.md#build-the-development-sdk) for native rendering.

## Share a drawing

Open [Signal Reef](index.html#play/reef). Change the receiver from `nv21` to `nv12` and press **Run**. In the Canvas tab, choose **PNG** for the 472 × 224 image or **HTML** for a copy that redraws the scene offline. The HTML file includes your source, inputs and attachments. Review them before sharing.

To compile your own version, download the RustV source as `reef.rv`. Run these commands with the Lantern Web SDK.

```sh
rustv1 preview reef.rv -o reef.png
rustv1 web reef.rv -o reef.html
```

Open `reef.html` and choose **Save PNG**. The file keeps the original pixel dimensions and transparency even on a narrow screen. **Console** shows any printed text. Use `--controls "A caption"` to put a caption below the drawing.

With the core SDK and an offline manual, use the same drawing with `rustv1 web --playground reef.rv -o reef.html`. That file also includes the RustV source.

The [last canvas you drew on successfully](lantern.md#save-a-drawing-as-a-png) is the picture. You can create other frames for temporary work. If you draw nothing, the first blank frame appears. A still has no replay or input loop. If you call `lantern.run` or `lantern.sketch`, the game takes over.

## Save a game in the playground

1. Open a live lesson such as [Firefly Cove](index.html#play/cove). Edit the program and press **Run**.
2. Choose **HTML** in the Canvas tab. Describe the controls. If a replay is available, choose **No replay**, **Lesson example** or **My recording**.
3. Choose **Download HTML**. Open the resulting file and try **Pause**, **Step one frame** and **Replays**.

A playground export includes your editable RustV source, every attachment, arguments, standard input and the [playground interpreter](playground.md#understand-the-browser-target). The player offers **Save RustV source** or **Save RustV project** to get the program back. [Star Ferry](index.html#play/ferry) includes three files. Review the inputs before sharing the file.

To send a solution to [Jelly Jam](index.html#play/jelly), choose **Replays → Record from start**. Solve a reef and press **Stop**. Open **HTML**, choose **My recording** and check the frame count. Your friend can play normally or choose **Replays → Watch example** to see your moves. If you changed the canvas size, record a new playthrough at that size.

**My recording** is off each time you open the dialog. Anyone with a copy of the file can read the recorded input, including key presses and text entered in the game. A shared source link always leaves recordings out.

## Save a personal best

A standalone game can [remember progress](api/storage.md) between visits. Call
`storage.best("comet-club", "score", points)?` when a run ends. The desktop
app saves under the user's data directory. An exported page saves in the
browser for that origin and path. Renaming the HTML file starts a separate
save. The editor, recordings and replays use temporary data so practice
runs cannot change live scores.

On the web, a successful frame sends updated values to the page. A storage
quota error or a conflicting update in a second tab leaves the previous
save alone. The player displays a warning and keeps the session running.
If the browser blocks access from the start, `storage.persistent()` returns
`false`. An HTML download or a replay never includes saved values.

## Save across tabs

Open the same exported game at the same address in two tabs. When the
first tab saves a high score, the second can read that score on its next
update after the browser sends a storage event. Returning to a suspended
tab checks for newer data too. In a form, keep unfinished edits separate
from the saved values. Load the latest record before asking the user to
[resolve changed cells](api/datagrid.md#compare-concurrent-edits).

Browsers with Web Locks serialize the final check and write for each page.
The lock covers publication only. It never waits for drawing or input.
Other browsers compare the previous data just before writing, so two
simultaneous saves can still race there.

If another tab publishes first, the player keeps that save. Look under
**Unpublished saves** for the other version. Choose **Download** to keep
the JSON or **Discard** to remove that draft after confirmation. A page
can keep four unpublished versions in local storage. Once those slots are
full, or if the browser refuses a write, download **Current session** before
closing the tab. Further changes in that session stay local. Drafts contain
the program's saved slots. Unsaved text in an input control stays in the app.

[Print Studio](lantern.md#open-a-draft-file) can open a downloaded draft
and compare it with the latest edition. For your own application, use the
[storage backup readers](api/storage.md#inspect-a-downloaded-draft) to
validate the file and show a preview before committing any changes.

## Export from the terminal

With the portable SDK and the offline manual, you can make a
playable HTML file from a starter or your own sketch. Try [Moon
Garden](index.html#play/garden) and give someone a copy they can remix.

```sh
rustv1 new --lantern --template garden song
rustv1 web --playground song -o song.html
```

Open `song.html` in a browser. Turn on sound and tap a few flowers. Use
**Save RustV source** to keep the code. To hear the same tune on a
different instrument, set `INSTRUMENT` to `"pluck"` in `song/main.rv`
and run the export command again. RustV checks the program before
replacing the page.

Unedited starters get the controls shown in the gallery. Once you change
the source, add your own instructions with `--controls "Tap a flower to
change its note. Space pauses."`. Set `--controls ""` to hide the hint.
Both options work in the compiled web player too.

The command looks for the matching manual in a folder called `site`
next to `rustv1`. In a checkout, `make docs` builds it there for
`build/rustv1`. If you downloaded the manual separately, extract it and
set `RUSTV_DOCS` to the directory containing `index.html` and `compiled`.
No server or browser automation is needed to export.

### Include a demo

Choose a game marked `[demo]` in `rustv1 new --lantern --list`. This
example includes a little recording that solves all three reefs.

```sh
rustv1 new --lantern --template jelly --with-demo choir
rustv1 web --playground --replay choir/demo.json choir -o choir.html
```

Open `choir.html` and choose **Replays** to watch the solution. The
recording stores inputs, so if you move a jellyfish in `main.rv` the
same moves may produce a new result. Omit `--replay choir/demo.json` to
share just the game. RustV never adds a recording simply because one is
next to the source.

### Take the editor offline

For an offline workshop on x86-64 Linux, run `make docs-toolchain` and
`make sdk-linux-playground` in a checkout. The resulting
`build/rustv-linux-playground-sdk.tar.gz` includes the core SDK, tutorials,
editor and exporter. Extract it on the destination machine and keep
`site` beside `rustv1`. From that directory you can open `site/index.html`
or make a game with two commands.

```sh
./rustv1 new --lantern --template parade harbor
./rustv1 web --playground harbor -o lights.html
```

Open `lights.html`, add a few lights and tap **Code**. This bundle supports
the [playground target](playground.md#understand-the-browser-target).
Opening a native window or compiling a game with `web` without
`--playground` requires the [Lantern SDK](lantern.md#use-the-linux-lantern-sdk).

Give `rustv web --playground` a file, a [project directory](toolchain.md#rustv-projects)
or several `.rv` files. For example, try `rustv web --playground main.rv score.rv -o game.html`.
The HTML includes every selected source, arguments after `--`, controls and any
`--replay FILE.json`. Only assets named by `embed_text` and `embed_bytes` travel
with it. Reserve the `.rv` extension for source files.
With multiple files, **Save RustV project** downloads a ZIP that reopens in
the [editor](playground.md#work-with-multiple-files). Review `rustv sources`
and any text in the recording before sharing.

Use up to 32 KiB per source file and 128 KiB of source in total. Besides
`main.rv`, a project can carry up to 32 files, each at most 128 KiB,
up to 1 MiB combined. The [playground's limits](playground.md#understand-the-browser-target)
still apply at run time. For a standalone WebAssembly module, use the
compiled target below.

## Compile a game with the SDK

With the Lantern Web SDK on your `PATH`, create a project and compile it.

```sh
rustv1 new --lantern sky
rustv1 web sky -o sky.html --controls "Drag to fly or use WASD"
```

Open `sky.html`. Focus the game for keyboard and controller input. Sound starts muted until you enable it. If your browser prefers reduced motion, press **Resume** to start. Use **Enlarge canvas** for a bigger view. Escape returns to the page when enlarged. The **Console** link appears when the program prints something.

The compiler checks and lowers the project, builds a WebAssembly module with the precompiled LanternEngine libraries, then places that binary in the player. The resulting game contains compiled code, its string constants, [embedded assets](lantern-assets.md), the supplied arguments and any explicitly included replay. Keep private information out of all of these. An existing output survives a failed build.

Build directly from the SDK examples. A project can also be a list of RustV files, each with its own imports.

```sh
rustv1 web docs/tutorials/kingfisher.rv -o pond.html --controls "Tap to change palettes"
rustv1 web docs/tutorials/bells.rv -o bells.html -- --silent
rustv1 web examples/lantern/firefly_cove.rv -o cove.html --replay examples/lantern/cove.json
```

The last command adds the recorded route to the five sparks. Start the game normally or choose **Replays → Watch example**. To use your own playthrough, record with `rustv1 run --record flight.json sky`, then pass `--replay flight.json` to `rustv1 web`. The file includes button names and typed text. The player checks replay structure and dimensions when you select it.

### Switch tabs during play

[Tea Break](index.html#play/tea) keeps its timer still when you leave the canvas. Try moving the keyboard focus to a button with Tab, then return to the game. A hidden page can miss animation frames. The next update still reports `focus_lost`, even when `focus_gained` is also true. Moving away clears held keys and pointer buttons and cancels active touches. Replays use their recorded input even if you click outside the player.

### What runs in a compiled game

| Area | Available in the Web SDK |
| --- | --- |
| Game loop | `use lantern;` with [`lantern.sketch`](lantern-sketch.md) for a drawing or `lantern.run` for a game. Share a state record and callback between the web game and desktop. |
| Still drawing | `use lantern;` with `lantern.frame`. The player displays the final canvas once. |
| Drawing | LanternEngine's software framebuffer, shapes, text, labels, pixel art, sprite sheets, [sprite rotation](sdl.md#rotate-an-image), [textured meshes](lantern.md#bend-a-sprite), animations, vectors and snapshots. |
| Input | [Focus changes](lantern.md#pause-when-the-player-leaves), focused keys, text input, primary pointer, scrolling, [multiple touches and pen pressure](lantern.md#draw-with-touch-or-a-pen) and a standard browser gamepad. Use `lantern.movement` to accept keys, D-pad or stick. |
| Audio | Enable `window.audio` for tones, noise, [notes, melodies, WAV and PCM clips](lantern-music.md). The engine mixes stereo samples at 44,100 Hz. Web Audio plays the buffers. |
| Standard modules | `bytes`, [`collections`](api/collections.md), `color`, `editing`, `encoding`, `geo`, [`grid`](api/grid.md), [`history`](api/history.md), [`json`](api/json.md#decode-a-known-shape) except compressed files, `math`, [`music`](api/music.md), [`option`](api/option.md), `pcm`, [seeded random draws and noise](api/random.md#replay-any-turn), `raster`, `resample`, [`result`](api/result.md), `sdl`, `seq`, [`storage`](api/storage.md), `text`, [`tween`](api/tween.md) and [`url.ip`](api/url.md#read-a-numeric-address). Use PNG, BMP or QOI for browser images, up to 512 pixels on each side in `raster`. |
| Byte data | [Edit bytes](language.md#edit-an-element) and export a tile with `encoding.hex`. Text, UTF-16, Base64, hexadecimal, SHA-1 and SHA-256 calls work offline. `encoding.open_aes256_gcm` requires the native SDK. |
| Assets | Use `embed_bytes` and `embed_text` for build-time assets or `lantern.pixel_art` to draw in code. A path in the source cannot load a file from the player's computer. |
| File output | `write_bytes(name, bytes)` offers a [Save button](playground.md#save-bytes-from-a-program) for the last file, up to 8 MiB in a compiled game. A player chooses whether to download it. The browser receives only the final path component. An empty name, `.`, `..`, ASCII control characters or a name over 240 UTF-8 bytes selects `rustv-output.bin`. |
| Replays | Save and load the [same JSON format as desktop](lantern.md#write-an-input-sequence). An example can be up to 2 MiB. |

For a desktop-only device, native fullscreen, captured mouse, rumble, a filesystem, background tasks or a host using `use lantern engine;`, build with the [native SDK](lantern.md). The compiled web target uses the browser for presentation and devices. The [native RustV-SDL build](sdl.md) supplies the desktop integration. Portable SDL operations compile from RustV for both.

Each exported application runs in its own worker. RustV's web target caps linear memory at 256 MiB. The player allows up to ten seconds to start the game and three seconds for a single update. If a game fails, check the console, try a native build and use `rustv1 preview` with the same replay to inspect the frame.

## Use the module in a different page

For programs with standard input and output, use
[`rustv web --console`](cli.md#export-a-console-program). The following
frame and device calls apply to drawings and games.

```sh
rustv1 web sky -o sky.wasm
```

A raw module has no host imports. You supply the player. The [worker implementation](../web/worker.js) shows how to use the module from JavaScript. Use one instance per run.

1. Encode a JSON object as UTF-8. Start with `{"args":[]}`. Optionally include a `replay` string containing a whole tape or set `record` to true.
2. Call `reserve(byteLength)` and copy the bytes to that offset in `memory.buffer`. A zero offset means the input was rejected. Get a fresh memory view after allocation.
3. Call `start()` once. For later updates, reserve and copy a [single input entry](lantern.md#write-an-input-sequence) and call `step()`. Send `{}` for neutral input and the default time step.
4. Each call returns a byte length. Read the UTF-8 JSON response at `message()`. A nonempty `error` ends the run. A non-null `game` describes a running callback. A completed program returns its exit `status`. For a drawing, `start()` returns `still: true` and `status: 0` in the response. Read the image once and skip `step()`.
5. When a frame is present, copy `width × height × 4` bytes in RGBA order from `pixels()`. Read `samples` interleaved 32-bit floats from `samples()` for stereo sound. Copy both buffers before the next update. The final response can still contain a drawing.
6. When `file` is present, it contains a filename and a byte count. Copy that many bytes from `file_bytes()` before the next `reserve`. Keep the latest offer until it is replaced or the program restarts. Download only in response to a user action. Treat the filename as untrusted data.

For optional persistent [saves](api/storage.md), pass a `saves` string
to `start`. The string is JSON that maps each namespace to its text slots,
such as `{"demo":{"score":"12"}}`. Use `"{}"` on a first visit. If a
successful response includes a `saves` object, serialize it as JSON for
the next visit. Omitted input selects temporary storage. An invalid snapshot
sets `invalid_saves` and the program runs with empty temporary storage.
Recording and replay ignore the snapshot.

For a running game you can refresh the snapshot between frames. Reserve
the UTF-8 length of a complete JSON snapshot and copy its bytes. Call
`refresh_saves()` before reserving the next input entry. A return of `1`
accepts the replacement without publishing it again. A return of `0`
retains the worker's previous state. Keep the snapshot out of the input
recording and read any pending downloads before reusing the input buffer.

## Build the Web SDK from source

Use the public [LanternEngine checkout](https://github.com/ktheindifferent/LanternEngine) and the [desktop SDK prerequisites](lantern.md#build-the-development-sdk). If your Rust installation lacks the matching WebAssembly standard library, run `make docs-toolchain` once. It verifies the toolchain archive and installs it under `build/`.

```sh
git submodule update --init stdlib/lantern stdlib/rustv-sdl
make compiler-lantern-web
build/lantern-local/rustv1 web docs/tutorials/glow.rv -o build/sky.html
make check-lantern-web
make sdk-linux-lantern-web
```

The pinned worker builds directly from RustV. The console target includes
the web runtime and the locked `constant_time_eq` comparison library.
A game adds the player engine and the RustV-SDL type declarations. The
browser supplies the canvas, input and sound. You don't need a desktop
SDL installation to run the result. The engine’s windowed Emscripten
target has its own SDL build.

The last command writes `build/rustv-linux-lantern-web-sdk.tar.gz`. This package includes both targets, the offline manual with its playground, and a matching compiler and linker. Extract it into its own directory. Game builds from that SDK need no Cargo, Node, network connection or separate WebAssembly installation. Desktop-only builds remain available through `make compiler-lantern`. Rerun `make compiler-lantern-web` after replacing the local installation with a desktop-only build.

To compare compiled games and native pixels, run `python3 tests/sdk/web_target.py build/lantern-local`. Use `--compare-playground` after `make docs` to compare every sample and pixel of the music and recording examples. Add `--browser` with Playwright, Chromium and Firefox installed to exercise actual browser controls and audio. Use **Licenses** in the player to save the notices. The player includes the engine revision and its notice from the desktop build. See [engine source and licensing](lantern.md#engine-source-and-licensing) for the terms of the selected revision.
