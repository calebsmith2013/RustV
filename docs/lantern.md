# Visual development with LanternEngine

Declare `use lantern;` at the top of a program. RustV keeps vector math, models and textures in the portable Lantern core. The engine-enabled SDK adds LanternEngine's software framebuffer, typography, sprites, native window, input and game loop through the same import. Run `rustv1 --lantern` to identify your engine and `rustv1 --sdl` to check the [RustV-SDL](sdl.md) implementation used by the native SDK.

![A sunset over a mountain lake drawn by the RustV postcard example](assets/postcard.png)

Use the [color and palette guide](color.md) to turn HTML colors into frame pixels, choose text contrast or render a six-row color study. [Try three gradients](index.html#play/swatches) in the playground.

## Start a game

With the RustV 0.0.8 portable SDK and its offline manual, run `rustv new --lantern sky` followed by `rustv play sky`. Save a change to restart the browser preview. [Inspect a frame or package the game](lantern-web.md#preview-a-game-while-you-edit).

[Draw your first sketch](lantern-sketch.md) with one callback, [paint a kitten](index.html#play/stack), [map a garden](lantern-sketch.md#map-a-garden) or choose a starter with `rustv1 new --lantern --list`. The command `rustv1 new --lantern --template sketch night` creates [Star Spiral](index.html#play/stars) in `night/main.rv`.

[Fly a paper lantern](index.html#play/glow) with the keyboard, stick or a finger. The same program is the starter in the Lantern SDK. With the SDK directory on your `PATH`, run these commands.

```sh
rustv1 new --lantern sky
rustv1 check sky
rustv1 run sky
rustv1 preview sky --frame 17 -o sky.png
```

The portable SDK can create and check this game. It checks the
frame operations, window settings and callback types using Lantern’s
public interface. To play it, open `sky/main.rv` in the
[playground](playground.md) or use the Lantern SDK for `run` and `preview`.

Edit `sky/main.rv` and run it again. Change the speed in `fly`, the two sky colors or the size of the paper shade. The starter uses one RustV file. Project creation leaves an existing `main.rv` alone.

With the [offline manual](lantern-web.md#export-from-the-terminal), run
`rustv1 web --playground sky -o sky.html` and open the result directly in
a browser. The page includes editable source. With the Lantern Web SDK,
use `rustv1 web sky -o sky.html` for [compiled WebAssembly](lantern-web.md#compile-a-game-with-the-sdk).

`rustv1 run` builds a temporary executable, runs it from your current directory and cleans up. Pass program arguments after `--`. You can also name individual source files. For example, [download the pocket instrument](index.html#play/bells) and try `rustv1 run main.rv -- --silent` to animate the bells without an audio device.

In a game, preview runs the actual update callback without opening a window. It supplies idle input and a fixed `dt` of one second divided by the configured frame rate. Frame zero is the first update. The default capture is frame zero. Preview keeps logical pixel dimensions regardless of the window scale. Code that reads a clock, files or random numbers can still vary. The compiler writes the image only after a successful run. Use `rustv1 build sky/main.rv -o sky-game` to keep an executable.

[Play Firefly Cove](index.html#play/cove) to see how the pieces fit together. Steer with a finger, mouse, stick, D-pad, WASD or arrow keys. Gather the five sparks, then return to the striped tower. Tap, press Enter or use the south button to play again. [Read the game](../examples/lantern/firefly_cove.rv) or download it in the playground.

## Deliver mail in Petal Post

[Petal Post](../examples/lantern/petal_post.rv) is a one-button game. Fly a bird through Honey Hill, Coral Coast and Moon Orchard. Collect 19 letters across the three maps.

![A teal bird follows a loop past letters and flower junctions in Petal Post](assets/petal-post.png)

Tap the playfield or press Space or Enter to start. Tap again to change loops at the next flower. A second tap cancels that change. You can take as many laps as you need. Finish a map before its gold time to earn a medal. **P** pauses and **R** retries the current map. The same controls appear below the flight path.

Run from the checkout with a [development SDK](#build-the-development-sdk). The [replay](../examples/lantern/petal_post.json) uses both clicks and the keyboard.

```sh
build/lantern-local/rustv1 test examples/lantern/petal_post.rv
build/lantern-local/rustv1 run examples/lantern/petal_post.rv
build/lantern-local/rustv1 preview --replay examples/lantern/petal_post.json --frame 781 examples/lantern/petal_post.rv -o build/post.png
```

With the Lantern Web SDK, build a single offline page. Open it locally to play or watch the delivery route.

```sh
build/lantern-local/rustv1 web --replay examples/lantern/petal_post.json examples/lantern/petal_post.rv -o build/petal-post.html
```

### Fly your own bird

[Draw three 16 by 16 poses in Finch](kernels.md) and export a sheet. Copy the game source to a new folder, put your sheet beside it as `petal_post.rvat` and rebuild. Include at least one visible pixel in every frame. The game precomputes reversed sprites for the trip back.

The loops are [centripetal splines](api/lantern.md#follow-and-pick-a-spline). `mark` places each flower using the nearest point on both paths. `fly` moves to the junction and spends any remaining travel on the new path. A letter counts if the bird passed it anywhere in that update.

## Play Reef Roll

[Reef Roll](../examples/lantern/reef_roll.rv) is a three-round search game built from one [sprite sheet](api/atlas.md), `reef_roll.rvat`. The yellow card shows the creature to catch. The next two cards give you a preview.

![A purple octopus on the yellow card and eight creatures swimming through a coral reef](assets/reef-roll.png)

Click the animal itself. Clicks on open water or transparent corners have no effect. You can also move the highlight with the arrows and choose with Space or Enter. Press **P** to pause, **R** for a new course or Esc to close the native game.

The first selection starts a 45-second clock. A wrong catch costs three seconds. Find 18 animals to win. The school changes places after the fourth and tenth catches. At the end, click or press Space to dive again.

Run from the checkout with a [development SDK](#build-the-development-sdk) or substitute the installed Lantern compiler. The game embeds its sheet at build time. Keep both files together.

```sh
build/lantern-local/rustv1 test examples/lantern/reef_roll.rv
build/lantern-local/rustv1 run examples/lantern/reef_roll.rv
build/lantern-local/rustv1 preview --replay examples/lantern/reef_roll.json --frame 165 examples/lantern/reef_roll.rv -o build/reef.png
```

Use the [Lantern Web SDK](#use-the-linux-lantern-sdk) for a compiled offline game. Open the page and choose the bundled replay to see a miss, a pause, keyboard input and all three rounds.

```sh
build/lantern-local/rustv1 web --replay examples/lantern/reef_roll.json examples/lantern/reef_roll.rv -o build/reef.html
```

### Swap the art

[Pack a sheet with Cutline](web-forms.md#pack-sprites-in-cutline). Download RVAT, copy the game source to a new folder and save your download beside the copy as `reef_roll.rvat`. Build that copy. The first eight frames should be distinct. Give each a visible shape at a 66-pixel size. The included replay targets the original art.

The game uses [atlas.destination](api/atlas.md) to place the visible pixels in each moving box. The same box goes to `atlas.pick` for hit testing. A fin or tentacle stays clickable after trimming and scaling. `lantern.rgba_sprite` creates the texture once. Drawing each animal only needs a region of that texture.

## Bank a pearl through the reefs

In [Tide Pool](../examples/lantern/tide_pool.rv), light all three stars with up to four pearls in each of three coves. Point toward a star or aim with the arrow keys. Click or press Space or Enter to fire. Press again to recall a pearl early. Press R to start over or Escape to quit.

![A pearl bouncing between two rotating reef walls in the third cove](assets/tide-pool.png)

Use a [development SDK](#build-the-development-sdk) or substitute the installed Lantern compiler for `build/lantern-local/rustv1`.

```sh
build/lantern-local/rustv1 run examples/lantern/tide_pool.rv
build/lantern-local/rustv1 test examples/lantern/tide_pool.rv
build/lantern-local/rustv1 preview --replay examples/lantern/tide_pool.json --frame 179 examples/lantern/tide_pool.rv -o build/pearl.png
```

Append `-- --silent` to the run command to disable audio. To watch the recorded route offline, build an HTML file and choose **Replays → Watch example**.

```sh
build/lantern-local/rustv1 web --replay examples/lantern/tide_pool.json examples/lantern/tide_pool.rv -o build/tide.html
```

The [physics world](api/physics.md) runs at 90 ticks per second. `physics.cast` sweeps a disc of the pearl’s radius to preview the first reflection. The preview stops at moving walls, which may have turned by impact time. Stars use a separate layer of sensors. Reading all begin events catches crossings between rendered frames. The [240-frame replay](../examples/lantern/tide_pool.json) completes all nine stars in five shots.

## Move between scenes

Keep `lantern.scene("title")` in your game state. On a button press,
call `lantern.change_scene(screen, "play", 0.6)`. Advance the clock once
per frame and draw the scene it names. Finish with
`lantern.fade(page, 0x102033, lantern.transition_alpha(screen))?`.
The change happens behind the darkest part of the fade. [Try the
scene clock](api/lantern.md#switch-scenes-during-a-fade) with half-second
steps, then [trace a frame](playground.md#trace-a-program).

[Pearlight](lantern-sketch.md#bring-the-harvest-home) uses the midpoint
of a fade to paint a new sky and reset the basket. Try following `play`
through the switch to see what carries over between groves.

## Light a scene

[Hang two lamps over a garden](api/lantern.md#light-a-night-garden) to
see the effect of ambient light, reflection and glow. In a game, move a
light by setting its center to the player's position. Draw the world, apply
`lantern.illuminate`, then add luminous details with `lantern.glow`. Use
`lantern.grade` to change saturation, darken corners or add scanlines.
Draw the score and menus last. These CPU effects share a RustV implementation
across the native window, playground and compiled web player.

## Add particles

Use [a burst](api/lantern.md#draw-a-burst-of-light) for a single impact.
Use [an emitter](api/lantern.md#float-embers-over-a-campfire) for steady
rain, smoke or sparks. Pass elapsed seconds and a seed to replay a moment
exactly. [Sample the stream](api/lantern.md#sample-a-continuous-stream)
to paint each particle with your own sprite.

## Save a drawing as a PNG

[Weave a tile](index.html#play/loom), choose **Download** and save the source as `main.rv`. The Lantern SDK can render it without a window, sound device or game loop.

```sh
rustv1 preview main.rv -o cloth.png
```

For a still, `preview` saves the canvas you last drew on successfully on the main thread. You can paint a small tile and stamp it onto an earlier canvas. Creating another frame, reading pixels or freezing a sprite leaves that canvas selected. If you draw nothing, the preview shows the first blank frame. The image keeps its original pixel dimensions and transparency. Printed output goes to the terminal.

A still has just frame zero. Omit `--frame` or pass `--frame 0`. Replays need a game loop. Once a game starts, the preview follows the game’s window, even if the callback creates more canvases. A build failure, failed draw or nonzero exit leaves any previous PNG in place.

In the playground choose **Save PNG** on the Canvas tab to save the picture directly. To send a drawing that runs offline, [save an HTML copy](lantern-web.md#share-a-drawing).

## Record and replay a game

Open [Firefly Cove](index.html#play/cove), select **Replays** in the Canvas tab and choose **Watch example**. The same program now runs with recorded input. Pause just before a pickup, step one tick at a time and see how the spark turns into a flash. Select **Restart** to take control.

Choose **Record from start** for a fresh run. This records game input including key names and any text your game receives. Use **Stop**, open **Replays** and select **Save JSON**. The browser keeps one recording in memory until you leave the lesson. A shared source link excludes recordings. **Open replay** loads the JSON on your device.

To send one playable file with your moves, choose **HTML → My recording** and [download the game](lantern-web.md#save-a-game-in-the-playground). Check for personal text before sharing your recording.

From the root of the SDK, try the same playthrough on desktop. The first command plays it in a window. The next two save a pickup and the final frame without any display or sound device.

```sh
rustv1 run --replay examples/lantern/cove.json examples/lantern/firefly_cove.rv
rustv1 preview --replay examples/lantern/cove.json --frame 42 examples/lantern/firefly_cove.rv -o spark.png
rustv1 preview --replay examples/lantern/cove.json examples/lantern/firefly_cove.rv -o lit.png
```

For your own project, run `rustv1 run --record flight.json sky`. Close the window normally to save. Choose a new filename each time. Open `flight.json` in the playground with the matching game source or run `rustv1 preview --replay flight.json sky -o flight.png`. Treat input files as personal data. Inspect them before sharing.

### Write an input sequence

The [example JSON](../examples/lantern/cove.json) sends six steering targets in sequence. This shorter file holds Right for 20 ticks, taps Space and steers toward a point for 30 ticks.

```json
{
  "version": 1,
  "frames": [
    {"keys": ["Right"], "ticks": 20},
    {"pressed": ["Space"]},
    {"left": true, "x": 120, "y": 65, "ticks": 30}
  ]
}
```

Each entry starts from neutral input. Optional top-level `width` and `height` must match the game. `ticks` defaults to one. `dt` gives seconds per tick and defaults to one divided by the target frame rate. Held values repeat. Text, deltas, wheel, clicks and explicit press and release edges apply on the first tick only. Transitions between held states also produce edges.

| Device | Fields |
| --- | --- |
| Window | `{"focused":false,"ticks":20}` puts the window in the background for twenty updates. The next `{}` brings it back. Set both `focusLost` and `focusGained` to true for a round trip in one update. |
| Keyboard | `keys`, `pressed` and `released` are lists of key names. `text` is committed text. |
| Pointer | `x`, `y`, `dx`, `dy` and `wheel` are numbers in game coordinates or scroll units. Use `left`, `right`, `clicked` and edges such as `leftPressed` or `rightReleased`. |
| Fingers and pens | Supply `contacts` with up to 16 [contact samples](#draw-with-touch-or-a-pen). Each ID must be positive and unique within a frame. |
| Controller | Omit `pad` to disconnect it. `{"pad":{"buttons":["South"],"axes":[0.75,0]}}` pushes the left stick right. `pad.pressed` and `pad.released` take button lists. Axes run in left X, left Y, right X, right Y, left trigger, right trigger order. |

A file can contain up to 36,000 ticks and 2 MiB. Longer live recordings keep the portion within those limits. Input drives the current code. Use the same starting assets, settings and arguments for a repeatable result. A wall clock, external services and unseeded randomness can change a run.

## Use the Linux Lantern SDK

On x86-64 Linux, extract `rustv-linux-lantern-web-sdk.tar.gz` into a directory of its own. The archive includes the native engine, the WebAssembly target, the offline manual and the linker. From that directory, try the same game in three ways.

```sh
./rustv new --lantern --template pearlight --with-tests orchard
./rustv test orchard
./rustv preview orchard --frame 17 -o orchard.png
./rustv run orchard
./rustv web orchard -o orchard.html
./rustv web --playground orchard -o editable.html
```

Close the game window to continue. Open `orchard.html` to play the compiled game, or `editable.html` to play and download a copy of the source. Use `./rustv play orchard --tests` for a live browser preview while you edit. Keep the SDK directory in place when running native builds.

## Build the development SDK

From a RustV checkout, initialize both standard library submodules. Git checks out the exact [LanternEngine revision](../stdlib/lantern.lock) and [RustV-SDL revision](../stdlib/sdl.lock) selected by this RustV commit. Neither submodule needs a local branch.

```sh
git submodule update --init stdlib/lantern stdlib/rustv-sdl
make compiler-lantern
build/lantern-local/rustv1 --lantern
build/lantern-local/rustv1 --sdl
```

### Build Lantern without Serde

`make compiler-lantern` uses [RustV records](portable-sdk.md#build-a-local-native-sdk-without-serde)
by default. Run a game from the same SDK that built the visual binding.

```sh
build/lantern-local/rustv1 run examples/lantern/tern_atlas.rv
make check-lantern
```

For a separate native installation use `make compiler-lantern-direct` and
`build/lantern-direct/rustv1`. A Rust host that imports `serde` or
`serde_json` needs `make compiler-lantern-serde` and
`build/lantern-serde/rustv1`. Rebuild the host with the complete kit
when switching. Use `make check-lantern-direct` or
`make check-lantern-serde` to verify that installation.

All three use the same pinned LanternEngine and RustV-SDL revisions and
support typed saves. The SDK builds its native dependencies once. A game
can then use the installed tools without a Cargo project.

### Build with the RustV engine modules

The [LanternEngine source](https://github.com/ktheindifferent/LanternEngine) uses RustV native modules and portable RustV calculations. The SDK supplies the same compiler and importer to the desktop and Web builds. The compiled Web worker selects `rustv-worker` to drain the mixer without dropping the tail of a voice. It has no browser window. Desktop games take input from the engine’s per-window state.

Write a native program in a single `.rv` file beginning with `use rust native;` or in a directory with a `main.rv` entry. Pass the directory when the program uses sibling modules. Both entry points expose `lantern_engine` and `sdl3_sys`. A portable SDK needs the installed `lantern` component and a matching native host.

```sh
sdk=build/lantern-local
"$sdk/rustv1" build --sdl-host stdlib/rustv-sdl/bindings/examples/surface.rv -o build/surface
"$sdk/rustv1" build --lantern-host game/main.rv -o build/game
```

The native SDK enables LanternEngine’s `gltf-import` feature. Call `lantern_engine::import_glb("scene.glb", &lantern_engine::GltfImportOptions::default())` to load a binary scene. The result contains the model, extracted images and an import report. Texture references use the image identifiers from the import. This preserves the scene’s hierarchy, materials, skins and animation tracks. The [portable model API](#textures-and-models) reads geometry without the desktop importer.

For an application that also has portable modules, use `rustv1 build -O --lantern-host src/native rustv/*.rv -o game`. The native directory supplies `lib.rv` and the portable modules supply the entry point. Existing `.rs` hosts continue to work. See [native project syntax](native-projects.md). Native modules can call platform APIs and must come from a trusted source.

### Preview an input method conversion

When a native game draws its own text preview, call
`Engine::request_text_editing()` on the main thread before creating the
engine. This lets the desktop choose the right mode before opening a
window. Leave the system preview enabled for a plain text field.

Enable `control.set_text_input(true)` while the field has focus. Apply
`input.text_input()` once to the saved value. Then draw any
`input.text_editing()` at the insertion point. A preview can change or
vanish without a commit. Its `start` and `length` count Unicode scalars
inside the preview. Use `input.text_editing_changed()` to refresh cached
text. On focus loss, call `control.set_text_input(false)`.

To move the candidate list as the cursor moves, pass the logical field
rectangle and the horizontal caret offset from its left edge to
`control.set_text_input_area((x, y, width, height), cursor)`. Lantern
maps the field through the current presentation scale and clips it to
the window. The desktop can override the placement. See the
[native name field](https://github.com/ktheindifferent/LanternEngine/blob/a5d359f6054061b3ab3afc03e35290215f584ff9/docs/rustv.md#preview-a-name)
for a complete update helper.

### Check a game without opening a window

Build the pinned Lantern Ink example to see how mouse, touch, pen pressure and replay fit together. Capture its first software frame with the dummy SDL drivers. The last command compares the complete image against the reference used by the SDK tests.

```sh
sdk=build/lantern-local
ink=stdlib/lantern/src/native/examples/rustv_ink.rv
"$sdk/rustv1" build --lantern-host "$ink" -o build/ink
SDL_VIDEO_DRIVER=dummy SDL_AUDIO_DRIVER=dummy SDL_RENDER_DRIVER=software \
  LANTERN_CAPTURE_FRAME=build/ink.ppm build/ink
"$sdk/rustv1" run tests/programs/lantern/ink_capture.rv < build/ink.ppm
```

Run `build/ink` without the capture setting to draw in a window. For your own native game, set `EngineConfig::startup_capture_path` to a writable file before starting the engine.

### Target Linux ARM64

The [direct engine build](https://github.com/ktheindifferent/LanternEngine/blob/a5d359f6054061b3ab3afc03e35290215f584ff9/docs/rustv.md#cross-compile-for-arm64-linux) accepts `--linux-arm64` with `--test` or `--player`. Use the [ARM64 SDL target](https://github.com/ktheindifferent/RustV-SDL/blob/d2e78a96142d16f93a912b05be7b93ca90f02493/docs/linux-arm64.md), GNU ARM64 linker and matching target libraries for all three parts of the game. This is a source build on a Linux x86-64 host. The downloadable Linux Lantern SDK still targets x86-64.

### Target Win64

Cross-compile the pinned Lantern Ink example on Linux x86-64 using the [Win64 build instructions](https://github.com/ktheindifferent/LanternEngine/blob/a5d359f6054061b3ab3afc03e35290215f584ff9/docs/rustv.md#cross-compile-for-win64). Set `RUSTV_COMPILER` to the absolute path of `build/rustv1` and `RUSTV_SDL_DIR` to the absolute path of `stdlib/rustv-sdl` before entering `stdlib/lantern`. The engine builder accepts `--win64` together with `--test` or `--player`.

The SDL binding and import library must come from one Win64 build. Ship its `SDL3.dll` beside the game. To check the first frame on the build host, run the Windows example under Wine as described in the engine guide, then return to the RustV checkout and run

```sh
build/rustv1 run tests/programs/lantern/ink_capture.rv < "$out/ink.ppm"
```

The checker reads the entire 640 × 360 software frame. A headless run can check replay and rendering, but still test the game on Windows with its real display, audio and input devices.

For a game's online worker, [build the Win64 JSON client](portable-sdk.md#call-a-json-service-from-win64) with the same backend as the engine. Keep network waits off the rendering thread.

### Target Android

Build Lantern Ink as a local debug APK on Linux x86-64. Start with
`make compiler-lantern-direct` and both submodules. Use CMake, Ninja,
GNU `readelf`, a JDK with `javac`, `jar` and `keytool`, Android platform 35,
build tools 35 or later and NDK 27. Set `ANDROID_HOME` and `ANDROID_NDK_HOME`
to the SDK and NDK directories. Install the selected target library for
the same backend you use to build the engine.

| Target | SDL profile | Backend target |
| --- | --- | --- |
| x86-64 emulator | `android-x86_64` | `x86_64-linux-android` |
| 64-bit Arm device | `android` | `aarch64-linux-android` |

From the RustV checkout, select the emulator profile or replace it with
`android` for Arm. The APK needs Android API 22 or newer. Use a fresh output
directory for each build or reuse the SDL build directory to retain
its debug signing key.

```sh
sdk="$PWD/build/lantern-direct"
compiler="$sdk/rustv1"
port="$sdk/sources/rustv-sdl"
backend=$(rustup which rustc)
out=$(mktemp -d "$PWD/build/phone.XXXXXXXX")
cmake -S "$port/port/cmake" -B "$out/sdl" -G Ninja \
    -DRUSTV_SDL_TARGET=android-x86_64 -DRUSTV_SDL_PROFILE=engine \
    -DRUSTV_SDL_BINDINGS=ON -DRUSTV_SDL_CARGO_BUILD=OFF \
    -DRUSTV_COMPILER="$compiler" -DRUSTV_NATIVE_RUSTC="$backend"
cmake --build "$out/sdl" --target SDL3-rustv SDL3-static SDL3-cargo
(
    cd build/lantern-src
    "$compiler" project lower src/sdk_build.rv > "$out/driver.rs"
    "$backend" --edition=2024 "$out/driver.rs" -o "$out/build-engine"
    "$out/build-engine" "$compiler" "$backend" --apk "$port" "$out/sdl" \
        "$out/ink" src/native/examples/rustv_ink.rv local.lantern.ink \
        "Lantern Ink" sensorLandscape 1.0 1
)
```

With one test device connected, run `adb install -r "$out/ink/game.apk"`
and open **Lantern Ink**. Draw two strokes, tap **Replay** and then **Clear**.
The [engine builder](https://github.com/ktheindifferent/LanternEngine/blob/a5d359f6054061b3ab3afc03e35290215f584ff9/docs/rustv.md#build-a-local-android-apk-with-rustv)
also accepts a native RustV module directory with `lib.rv`. Supply an entry
point with `lantern_engine::android_main!`. The final four arguments give
the label, orientation, version and version code. Append `--internet` only
for an app that needs the network. A game that links its own worker can
use the [Android JSON client](portable-sdk.md#call-a-json-service-from-android)
and the [SDL packager](sdl.md#package-a-local-android-app).

### Resume a game from a private file

The [checkpoint example](../tests/programs/lantern/checkpoint.rv) saves a format version, player ID and visit count in a JSON array. Run it twice in a new application directory. The second process should print `Player 9007199254740993, visit 2`.

```sh
build/lantern-local/rustv1 build --lantern-host tests/programs/lantern/checkpoint.rv -o build/checkpoint
root=$(mktemp -d)
build/checkpoint "$root"
build/checkpoint "$root"
```

`FileStorage::read_private` takes a logical name and a byte limit. Only a missing record starts a new game. The example checks the schema and counter before encoding the next state. `write_private` syncs a sibling file and replaces the prior record. The data is **plaintext**. Use a trusted application directory. On Unix new files request mode 0600 and reads reject files with permissions for other users. Serialize updates to a slot when multiple processes can change the same value.

For native game messages use `lantern_engine::json::from_slice` and `to_vec`. An integer in this codec can use all 64 bits. Send an ID as a string if your peer uses JavaScript numbers. See [message fields and limits](https://github.com/ktheindifferent/LanternEngine/blob/main/docs/json.md) for object records. For browser games with a canvas and SDL input, see [the direct Emscripten player](https://github.com/ktheindifferent/LanternEngine/blob/main/docs/rustv.md). The RustV web worker runs without a window.

### Build a standalone game SDK

Use this Linux kit for a game or a desktop UI that needs Lantern, local
files, sound and the [command modules](toolchain.md#build-a-standalone-command-sdk).
Initialize the [engine and SDL submodules](../stdlib/README.md) and use the
same build tools as the native SDK.

```sh
make compiler-lantern-standalone
kit=build/lantern-standalone/rustv
"$kit" --lantern
"$kit" --sdl
"$kit" capabilities --json lantern.run
"$kit" test examples/lantern/tern_atlas.rv
"$kit" run examples/lantern/print_studio.rv
```

Move the whole `build/lantern-standalone` directory to keep the compiler,
engine and runtime together. The installer checks the command libraries
against their build identity and stages a fresh visual adapter for those
libraries. Games use RustV records and the pinned RustV-SDL build. There
are no third-party Rust libraries in this profile. The command and game
targets build without Cargo. Keep the native bootstrap toolchain, CMake,
Ninja, an archiver and a linker available when building from source.

For a Linux game with database clients, TLS and local Git operations, use
[the combined developer kit](toolchain.md#combine-lantern-and-the-linux-developer-sdk).
Build it with `make developer-lantern` and run
`build/lantern-developer/rustv run examples/lantern/print_studio.rv`.
This keeps `build/lantern-standalone` available for games using the smaller
set of system libraries.

For native scenes the kit includes a RustV module builder. It handles
`project lower FILE.rv`, `project verify SOURCE` and
`project emit SOURCE -o NEW_DIRECTORY --modules-only`.
A source tree can combine native modules with ordinary RustV helpers.
Run `project verify` to check lowering before a build. It reports both
module counts or lists translation errors by source path. It leaves the
source tree unchanged. Build the scene to check native types and linkage.
Use the [full development kit](#build-the-development-sdk) for Rust
project conversion, the full native syntax checker and source maps.

The same compiler accepts `use lantern;` applications and native scenes
built with `--lantern-host`. Run `make check-lantern-standalone` for the
device, drawing, input and save tests. The [full development kit](#build-the-development-sdk)
also provides SQLite, TLS and live database clients.

The standalone game kit includes all fourteen [command packages](toolchain.md#use-packages-in-a-standalone-command). Try `build/lantern-standalone/rustv run tests/programs/packages/standalone.rv` after moving it. The example reads and compresses a private note, checks the ZIP size and serves its status over loopback. For a local scoreboard or inventory, try the [SQLite example](../examples/database/README.md).

### Use a matching checkout

The engine builder exports the pinned Git object into the build directory. Uncommitted changes stay outside that export. Set `LANTERN_ENGINE_DIR` to use another clone containing the same commit. `RUSTV_SDL_DIR` may point to another checkout containing the exact locked driver and binding sources.

For an existing project, match its engine revision before comparing movement or rendered frames. Set `LANTERN_ENGINE_REVISION` to a full, lowercase commit ID present in the checkout. For example, to use the commit recorded by the current project for its `lantern_engine` submodule, run these commands in the RustV tree.

```sh
project=/path/to/game
export LANTERN_ENGINE_DIR="$project/lantern_engine"
export LANTERN_ENGINE_REVISION="$(git -C "$project" rev-parse HEAD:lantern_engine)"
make sdk-linux-lantern
build/lantern-local/rustv1 --lantern
```

For older engine revisions without per-window contacts, the SDK adds a Linux [input observer](../native/visual/contact_stream.rv) to the staged event loop. The observer reads window focus, touch and pen events after the [RustV-SDL coordinate transform](sdl.md#follow-a-tap-into-a-game). The builder checks the location of this hook and fails on an unfamiliar event loop. Your checkout stays unchanged.

The selected engine must provide the SDK's API and use the same locked graphics dependencies. The builder checks the lock before compiling the engine. Use `unset LANTERN_ENGINE_REVISION` to restore the default on the next build.

Building the Linux SDK from source needs the RustV toolchain, CMake 3.20+, Ninja, a system linker and an archiver. See the [SDL build guide](sdl.md#build-from-source). The SDK mirror supplies all public Cargo dependencies offline. On Linux, `tools/build_lantern.py` builds the pinned engine with its RustV driver and the standalone RustV-SDL library. The engine and its SDL binding are staged alongside the SDK's `rustv_visual` adapter in `lantern-engine/`. This step needs no Cargo packages. The compiler, other SDK packages and the web worker still use the offline mirror. The resulting `build/rustv-linux-lantern-sdk.tar.gz` includes LanternEngine and the static SDL3 build. The regular `make compiler` and `make sdk-linux` targets build the portable core independently.

### Engine source and licensing

Read `lantern-engine/NOTICE` in the SDK to identify the engine commit and its declared license. The default revision uses `GPL-3.0-only`. If you select a revision with different or missing terms, the packager marks that build for local testing. The [offline playground](playground.md) runs RustV games without bundling the engine.

For the default revision, RustV includes the GPL text, the exact staged engine sources under `sources/lantern/` and a `lantern-engine/SOURCES.sha256` inventory. The Web SDK also includes its adapted source under `sources/lantern-web/`. From the extracted SDK, check the desktop sources with the first command. Run the second in a kit that also includes the web target.

```sh
(cd sources/lantern && sha256sum --check ../../lantern-engine/SOURCES.sha256)
(cd sources/lantern-web && sha256sum --check ../../lantern-web/SOURCES.sha256)
```

### Use the matching SDK

The local engine installation keeps a matching snapshot of the compiler and SDK libraries. Rerun `make compiler-lantern` to pick up changes to the compiler or standard library. With `LANTERN_ENGINE_DIR` set, `make check-docs` refreshes that installation before comparing the browser drawing to native pixels.

Extract the Lantern SDK and run its `rustv1` directly to build an application from RustV source with no additional crates. Keep the unpacked directory in place while running its applications. The following examples use the development compiler.

```sh
build/lantern-local/rustv1 build examples/lantern/postcard.rv -o build/postcard
build/postcard > build/postcard.png
build/lantern-local/rustv1 build examples/lantern/window.rv -o build/window
build/window
```

## Paint a frame

The [postcard](../examples/lantern/postcard.rv) uses an offscreen `lantern.Frame`. It needs no display. A frame handle can be passed to helpers or copied. All copies draw into the same surface. Take an immutable `image` snapshot before modifying the frame again.

```rustv
use lantern;
use std io;

fn main() -> result<unit> {
    let page = lantern.frame(240, 144)?;
    lantern.clear(page, 0x182543);
    lantern.circle(page, 120.0, 72.0, 40.0, 0xffc37c)?;
    let image = lantern.snapshot(page)?;
    return io.write_bytes(lantern.texture_encode_png(image));
}
```

The origin is the top left. Positive x goes right and positive y goes down. Supply coordinates as `f32` values and extents as `int`. Coordinates round to the nearest pixel and may extend outside the canvas. Drawing clips to the frame. Use `0xRRGGBB` for colors or `lantern.rgb(red, green, blue)` to clamp each channel into the byte range. Pixels read back as `0xRRGGBBAA`, including alpha.

| Operation after `lantern.` | Purpose |
| --- | --- |
| `frame(w, h)?`, `width(f)`, `height(f)` | Allocate or inspect a frame. Each side is 1–8192 pixels with at most 16,777,216 pixels total. |
| `clear(f, color)`, `transparent(f)` | Fill the frame with an opaque color or clear all channels. |
| `set(f, x, y, color)?`, `pixel(f, column, row)` | Draw one pixel or read an `option<int>` at an unsigned index. Out-of-range reads give `none()`. |
| `rect(f, x, y, w, h, color)?`, `outline(f, x, y, w, h, color)?` | Paint a filled rectangle or its border. |
| `rounded_rect(f, x, y, w, h, radius, color)?` | Clamp the corner radius to half the shorter side. |
| `blend_rect(f, x, y, w, h, color, alpha)?` | Blend with alpha from 0 through 255. |
| `gradient(f, x, y, w, h, top, bottom)?` | Interpolate colors vertically. |
| `line(f, x0, y0, x1, y1, color)?` | Connect two points. |
| `circle(f, x, y, radius, color)?` | Draw a filled circle with a floating point radius between 0 and 4096. |
| `triangle(f, a, b, c, color)?` | Fill a triangle between three `lantern.Vec2` positions. |
| `measure(value, scale)?`, `text(f, x, y, scale, value, color)?` | Measure a string as `lantern.Vec2` or draw it. Scale runs from 1 through 32. |
| `sprite(image)`, `blit(f, sprite, x, y, w, h)?` | Convert a texture once, then reuse its pixels in scaled, alpha-aware draws. |
| `freeze(f)?` | Copy the frame into a sprite. Draw the background once, freeze it, then blit that sprite before drawing moving objects. Later changes to the frame leave the sprite intact. |
| `snapshot(f)?` | Copy the frame to a standard RustV `image`. |

### Draw and animate sprites

[Fly the mail route](index.html#play/mail). The plane points along its path. Subtract the previous position from the new one and use `math.degrees(math.atan2(dy, dx))` for a sprite whose nose points right. Screen y increases downward, so positive angles turn clockwise. Draw the original sprite at each new angle to keep its details sharp. For a fixed set of headings, build a list with `lantern.rotate_sprite` once and use `lantern.draw_centered` while playing.

Use either helper to turn a right-pointing arrow. The middle arrow turns 45 degrees in one call. The last one reuses a saved sprite.

```rustv playground id=turn-arrows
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

[Restore a postcard](lantern-assets.md#restore-the-picture-in-aurora-post) using `lantern.rgba_sprite(width, height, pixels)?`. The sprite keeps a copy of its tightly packed RGBA bytes. Use it after an edit and draw it again on each frame.

[Take the Star Ferry](index.html#play/ferry) to use a PNG in a game. Load the sprite once with `lantern.decode_sprite(embed_bytes("ferry/boat.png"))?`. The same call accepts BMP and QOI. [Art and project files](lantern-assets.md) covers editing attachments and building a game with its own assets.

The native engine uses [RustV-SDL surface copies](sdl.md) for indexed artwork and packed colors. A palette change updates the lookup table the next time SDL copies from that surface.

[Kingfisher Pond](index.html#play/kingfisher) shows how to [recolor and resize a sprite](sdl.md#recolor-a-sprite) using the RustV-SDL module. Prepare the variants at startup and switch them during the game.

In [Lightkeeper](index.html#play/lightkeeper) a whole scene starts with `sdl.surface(128, 80, 0x142051ff)?`. Add a strip of light, scatter the stars and [paint the tower](sdl.md#paint-a-surface). Pass the resulting image to `lantern.sprite` once, then draw the sprite as often as you like.

[Animate a butterfly](index.html#play/flutter) uses two poses in one small picture. You can draw the picture in the same file as your game. Try this four-color moth or load a PNG to use your own art.

```rustv
let moth = lantern.pixel_art([
    "11...11",
    "121.121",
    ".10301.",
    ".21012.",
    "..0.0..",
], [0x21243a, 0xff7749, 0xffce61, 0xfff4ce])?;
let sprite = lantern.sprite(moth);
```

Each digit picks a color, starting at `0`. Use `A` through `F` or `a` through `f` for colors 10 through 15. Spaces and dots leave pixels clear. Use 1 to 16 RGB colors and equal rows, with 1 to 512 pixels on each side. `pixel_art` returns an `image` even on the core SDK.

Convert images to sprites once before the game starts. Store the sprite or list of frames in your game state and reuse it.

| Call | What you get |
| --- | --- |
| `lantern.sprite_size(sprite)` | A `lantern.Vec2` with the original width and height. |
| `lantern.rotate_sprite(sprite, degrees, filter)?` | Cache a new sprite turned clockwise about its center. Use `"nearest"` for hard edges or `"linear"` for smooth motion. |
| `lantern.draw_rotated(page, sprite, point, degrees, filter)?` | Turn and draw the original at a fixed center each time. A negative angle turns counterclockwise. See [rotation and transparent margins](sdl.md#rotate-an-image). |
| `lantern.draw_centered(page, sprite, point)?` | Draw at the native size. The center pixel of an odd-sized sprite lands on `point`. |
| `lantern.flip_sprite(sprite, true, false)` | A horizontal mirror. The second flag flips vertically. |
| `lantern.sheet(sprite, 4, 2)?` | Eight equal cells, left to right, then top to bottom. The grid must divide the image exactly. Use up to 4,096 cells. |
| `lantern.animate(frames, seconds, 8.0)?` | The current sprite, looping at eight poses per second. Use a nonempty list, nonnegative elapsed seconds and a positive rate. |

Add `event.dt` to the elapsed time in each callback. Returning the updated time lets the next callback pick up where you left off. For a ping-pong cycle of three frames, build `[poses[0], poses[1], poses[2], poses[1]]` once and pass it to `animate`.

### Load a packed sprite

[Draw your own tile in Pocket Pixels](lantern-assets.md#draw-a-tile-in-pocket-pixels), or use one tile and two palettes for a pair of jewels. The upper-left pixel is transparent because the first ink has zero alpha. Both jewels use the same 16 bytes. An uncompressed RGBA copy of an 8 by 8 image would take 256 bytes before counting file headers.

```rustv playground id=two-gems
use lantern;
use std sdl;

fn main() -> result<unit> {
    let gem = hex"05501fe47ea97ae95ae5169405500140";
    let spec = sdl.index_spec(2, "msb")?;
    let ruby = lantern.indexed_sprite(gem, 8, 8, spec, [0, 0x85235fff, 0xf34e78ff, 0xffe0b2ff])?;
    let jade = lantern.indexed_sprite(gem, 8, 8, spec, [0, 0x11666bff, 0x29d692ff, 0xf5f8bdff])?;
    let page = lantern.frame(144, 80)?;
    lantern.clear(page, 0x18203a);
    lantern.blit(page, ruby, 12.0, 12.0, 56, 56)?;
    lantern.blit(page, jade, 76.0, 12.0, 56, 56)?;
    print(int_text(sdl.index_bytes(8, 8, spec)?));
    return ok(());
}
```

```text
16
```

In a game, create your variants once before `lantern.run` and store the sprites in your state. The direct loader gives you a `lantern.Sprite` without allocating an intermediate image handle. To edit the indices or make a tile from a picture, see [packing a sprite](sdl.md#pack-a-sprite-into-a-few-bytes).

### Tint a sprite sheet

A sprite sheet can stay in one piece. Here a single row holds a five-pixel diamond and a five-pixel star. The white pixels take on the tint and each dot stays transparent. Try switching the second call’s cell index from `1` to `0`.

```rustv playground id=jewels
use lantern;
use std sdl;

fn main() -> result<unit> {
    let jewels = lantern.pixel_art([
        "..0....0..",
        ".000...0..",
        "0000000000",
        ".000...0..",
        "..0....0..",
    ], [0xffffff])?;
    let sheet = lantern.sprite(jewels);
    let page = lantern.frame(128, 64)?;
    lantern.clear(page, 0x182139);

    let gem = lantern.cell(sheet, 2, 1, 0)?;
    lantern.draw_region(page, sheet, gem, sdl.rect(8.0, 12.0, 40, 40), 0x53dbcaff, "blend")?;
    lantern.draw_cell(page, sheet, 2, 1, 1, sdl.rect(36.0, 16.0, 32, 32), 0xffb047ff, "add")?;
    lantern.draw_tinted(page, sheet, sdl.rect(76.0, 22.0, 40, 20), 0xf383b5ff, "blend")?;
    return ok(());
}
```

- `lantern.cell(sheet, columns, rows, index)?` gives an `sdl.Rect`. Cells count from zero across the first row and then down. The grid must divide the sheet evenly and contain 1 to 4,096 cells.
- Use `lantern.draw_cell` for regular grids and `lantern.draw_region` for hand-packed sheets. Each source box must fit the sprite. The destination can extend off the frame. No temporary sprite is needed.
- `lantern.draw_tinted` draws the whole sprite. A tint of `0xffffffff` keeps every channel. Set its last byte to `80` for about half opacity with `"blend"`. Try `"add"` for sparks against a dark sky.
- Each call writes into the current frame. To keep the original picture and get a new image, use [`sdl.blit` or `sdl.blit_region`](sdl.md#copy-part-of-an-image).

### Draw a trimmed frame

[Pack a sprite atlas](api/atlas.md) to keep named animation frames together. Each frame remembers its original size. Scale that size to your display box, then place the cropped pixels with `atlas.destination`. This keeps frames with different transparent borders aligned.

```rustv playground id=atlas-spark
use lantern;
use std atlas as a;
use std math;
use std sdl;

fn main() -> result<unit> {
    let art = lantern.pixel_art([
        ".......",
        "....0..",
        "...010.",
        "....0..",
        ".......",
    ], [0xffb544,0xfff3ca])?;
    let glow = a.Sprite("spark",7,5,image_bytes(art));
    let sheet = a.pack([glow],a.Options(16,16,1,1,1,false))?;
    let (w,h) = a.size(sheet);
    let sprites = lantern.rgba_sprite(w,h,a.pixels(sheet))?;
    let page = lantern.frame(140,100)?;
    lantern.clear(page,0x182139);
    let frame = a.frames(sheet)[0];
    let r = frame.region;
    let src = sdl.rect(math.from_int(r.x),math.from_int(r.y),r.width,r.height);
    if let some(d) = a.destination(frame,140,100)? {
        let dst = sdl.rect(math.from_int(d.x),math.from_int(d.y),d.width,d.height);
        lantern.draw_region(page,sprites,src,dst,0xffffffff,"blend")?;
    }
    ok(())
}
```

Load a saved sheet with `atlas.decode` and build the sprite once per texture. Use `atlas.find` to select each frame by name. For a clickable sprite, subtract the display box origin from the pointer position and pass the local coordinates to `atlas.pick` along with the box size and alpha threshold.

### Ride a curve

[Ride the Night Line](index.html#play/night) across the bay. Tap to switch tracks. The car picks up a star when it reaches the right place on the right track. If you miss one, the car turns around at the end.

A curve has two endpoints and two handles. Move the handles higher or lower to change the bend. Here we draw the path and stop the car halfway along it.

```rustv playground id=cable
use lantern;

fn main() -> result<unit> {
    let page = lantern.frame(180, 86)?;
    lantern.clear(page, 0x1d1842);
    let cable = lantern.bezier(
        lantern.Vec2(8.0, 10.0), lantern.Vec2(48.0, 67.0),
        lantern.Vec2(132.0, 67.0), lantern.Vec2(172.0, 10.0), 32)?;
    lantern.draw_path(page, cable, 0xb5abda)?;
    let here = lantern.follow(cable, 0.5)?;
    lantern.line(page, here.x, here.y, here.x, here.y + 8.0, 0xffefaf)?;
    lantern.rounded_rect(page, here.x - 10.0, here.y + 8.0, 20, 12, 3, 0xfc7661)?;
    return ok(());
}
```

- `lantern.bezier(start, handle_a, handle_b, end, segments)?` samples a cubic curve as 1 to 1,024 straight segments. More segments make a smoother line. For a path through exact waypoints, use `lantern.route(points)?` with 2 to 1,025 points.
- For a smooth curve through the exact waypoints, use [`lantern.catmull_rom(points, steps, closed)?`](api/lantern.md#follow-and-pick-a-spline). Sample by distance with `lantern.sample_route` or find the closest point to a click with `lantern.nearest_route`.
- Build the `lantern.Route` once. Its `points` are the positions along the line. Each entry of `stops` gives the distance from the start in pixels. The last distance is `length`. Call `lantern.route` again after editing the points to refresh the distances.
- `lantern.follow(route, progress)?` measures a fraction of the total length. Use `0.0` at the start and `1.0` at the end. Values outside that interval stop at the nearest end. A route with zero length stays at its first point.
- For constant speed, advance progress by `event.dt * pixels_per_second / route.length` when `route.length` is positive. The car in Night Line spends the same time on either crossing, so the longer route moves faster in pixels per second.
- `lantern.draw_path(frame, route, rgb)?` draws consecutive line segments. Positions and handles must be finite and within ±16384 pixels. For a closed loop, repeat the first point at the end.

### Bend a sprite

Open [Sky Carp](index.html#play/carp), press M and change the wind with the arrows. The yellow lines show how a row of triangles holds a single piece of fabric. Select `wave` in the source. Follow the two points added for each column. Changing their screen positions makes the tail bend. The texture coordinates stay fixed so each scale stays on the same part of the fish.

For a sign or a banner you can start with four corners. This example also draws a triangular pennant using the same art.

```rustv playground id=pennant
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

- `lantern.draw_quad(page, sprite, top_left, top_right, bottom_right, bottom_left)?` draws two triangles joined along the top-left to bottom-right diagonal. Pass points in outline order. The mapping is affine within each triangle. Split a large bend into smaller faces for a smoother effect.
- `lantern.vertex(x, y, u, v)` puts a point on the screen and picks the corresponding place on the sprite. The top-left corner has texture coordinates (0, 0). The bottom-right has (1, 1). For a tint, use `sdl.vertex` with an extra `0xRRGGBBAA` color.
- `lantern.draw_mesh(page, sprite, vertices, indices)?` draws each triple of indices in order. Vertices are zero-based. A shared edge belongs to one face. To use successive triples of vertices directly, pass `list<int>()` for the indices.

The [mesh rules and limits](sdl.md#draw-textured-triangles) apply to both helpers. They use the [RustV rasterizer](../core/sdl/mesh.rv) with Lantern's straight-alpha blending, including when you start on a transparent frame.

### Text styles

The engine and playground include a pixel font and three sizes of Noto Sans Mono. [Moon Garden](index.html#play/garden) draws its instrument controls and notes with the pixel font. Create a `lantern.TextStyle` with `lantern.typeface(font, scale)`. Choose `"pixel"`, `"ui"`, `"readable"` or `"comfortable"`. Use the same style to measure and draw a label.

```rustv
let mut style = lantern.typeface("readable", 1);
style.width = 280;
style.align = "center";
style.line_spacing = 3;
style.shadow = some(0x181c26);
let bounds = lantern.measure_label("Welcome to RustV", style)?;
lantern.label(page, 16.0, 32.0, "Welcome to RustV", 0xffddaf, style)?;
```

The `width` field controls word wrapping in pixels. Zero disables wrapping. A positive width up to 8192 gives `"left"`, `"center"` and `"right"` alignment a column to work with. `letter_spacing` and `line_spacing` accept 0 through 64 before scaling. `shadow` defaults to `none()`. A font may substitute a glyph when it lacks a character. When a layout includes a QR code, [check the finished frame](qr.md#check-a-symbol-after-drawing) to make sure the label leaves the symbol readable.

For a proportional font from a file, follow [Draw a proportional label in a cell](api/lantern.md#draw-a-proportional-label-in-a-cell) with the native Lantern SDK. Measure the text with `lantern.font_measure` before drawing. Its width tells you how much room to reserve, even if `lantern.font_draw` clips the visible text to a smaller cell.

The renderer reads simple and composite TrueType outlines, CFF 1 paths and the first face of a collection. It keeps up to 8,192 masks or 16 MiB of coverage per font stack. Reuse the font between frames. The first face sets the baseline. Later faces supply missing characters. This is per-character layout without bidirectional reordering, script shaping or CFF2 variation support.

## Open a window

The [window example](../examples/lantern/window.rv) draws a marker you can drag or steer with the keyboard or a gamepad. Use `lantern.window(title, width, height)` to create settings. Set `scale`, `fps`, `fullscreen` and `text_input` on a mutable local. Defaults are 1, 60, false and false. Set `capture_mouse` for relative movement. Sound is opt-in with `audio` and the initial `volume` is 0.7. Call `lantern.run(settings, initial_state, update)` from the main thread. Only one window loop may run at a time.

The callback takes a `lantern.Frame`, a `lantern.Input` and a value of the initial state's type. Return `ok(some(next))` to continue, `ok(none())` to close or `err(message)` to return an error to the caller. Window-close events also end the loop. A callback can await RustV work. Long operations delay the next frame.

* `event.frame` starts at zero. `event.dt` measures the update interval in seconds.
* `event.mouse_x`, `event.mouse_y`, `event.mouse_dx`, `event.mouse_dy` and `event.wheel` are floating point values. `event.left` and `event.right` report held buttons. `event.clicked` reports a left click. Use `left_pressed`, `left_released`, `right_pressed` and `right_released` for the button transitions.
* `lantern.down(event, "Left")` reports a held key. `lantern.pressed(event, "Escape")` reports the transition. `lantern.released(event, "Space")` reports when a previously held key is up. Key names are case sensitive. The Enter key is named `Return` in both programs and replays. Use `A` through `Z`, `Num0` through `Num9`, arrow names, `Space`, `Return`, `Tab`, `Backspace` or other [supported key names](../native/visual/lantern.rv). Unknown names yield false. Read typed characters in `event.text` with text input enabled.

For a display-free smoke test run `SDL_VIDEO_DRIVER=dummy build/window --smoke`. The callback completes four frames and exits. This binding targets the Linux software presenter. The native callback receives a snapshot of this update. If you store a copy, its buttons and coordinates stay readable. Sending commands through an old snapshot returns an error. A callback can request up to 64 effects per update.

### Pause when the player leaves

[Play Tea Break](index.html#play/tea). Tap to start a cup, switch tabs and come back. The tea stays at the same strength until you choose to resume. See the [complete game](tutorials/tea.rv) and its [three-cup replay](tutorials/tea.json).

* `event.focused` reports whether the game window or browser canvas has keyboard focus. Headless previews and replay entries without a `focused` field default to true.
* `event.focus_lost` and `event.focus_gained` last one update each. Both can be true if the player leaves and returns between frames. A native game starts from the final window state after setup.
* The game decides what to pause. Keep the timer in the state you return, since `event.frame` counts updates even when you leave the timer alone. Skip the elapsed interval on the first update back.

```rustv playground id=tea-timer
use lantern;

fn update(lantern.Frame page, lantern.Input e, f32 seconds) -> result<option<f32>> {
    let mut clock = seconds;
    if e.focused && !e.focus_lost && !e.focus_gained {
        clock += e.dt;
    }
    lantern.clear(page, 0x153638);
    let label = if e.focused { "BREWING" } else { "PAUSED" };
    lantern.text(page, 12.0, 12.0, 2, label, 0xffefc6)?;
    lantern.circle(page, 20.0 + clamp(clock * 12.0, 0.0, 120.0), 50.0, 5.0, 0xffb943)?;
    return ok(some(clock));
}

fn main() -> result<unit> {
    return lantern.run(lantern.window("Tea timer", 160, 72), 0.0, update);
}
```

This short timer resumes automatically. In Tea Break, `update` remembers a pause after `focus_lost` and waits for a fresh tap, Space, P or the south button. The example replay also tests losing and regaining focus between two frames.

## Inspect rows in a virtual table

[Signal Desk](../examples/lantern/signal_desk.rv) generates 24 hourly samples for each of six fictional stations. Its 976 × 536 canvas fits the Playground and shows nine rows at a time. Filter by station, toggle the temperature threshold or click a heading to sort. A second click reverses the order. A third restores the original sequence. The sidebar follows the active cell until you press Enter or click Toggle pin. The pinned reading keeps its station and hour when you filter or reorder the table.

![Signal Desk showing six selected cells and an hourly chart for Reed Cove](assets/signal-desk.png)

Run the app with a Lantern SDK. The Linux Lantern SDK includes the matching replay files beside the examples in `examples/lantern`. For an offline web page with a replay, add the Lantern Web component.

```sh
rustv run examples/lantern/signal_desk.rv
rustv web --replay examples/lantern/signal_desk.json examples/lantern/signal_desk.rv -o signal-desk.html
```

Drag across several cells or extend the selection with Shift and the arrow keys. Press Ctrl+C or Command+C on a clipboard-enabled desktop to copy CSV. Focus a cell and press Control+Space to request a sort. Tab traverses cells in order and passes focus back to the form at the last cell. Use Ctrl+End to jump there. Reset filters restores source order and removes the pin.

The [grid](api/datagrid.md) stores display positions. Signal Desk keeps a separate list of record IDs and rebuilds it after a new sort, filter or change in the sorted values. The [renderer](api/lantern.md#browse-a-table) receives nine rows even near the end of the data. For a remote source, request the visible interval from your service and keep an independent limit on clipboard exports.

### Review wind corrections

Select a reading, then click **−1** or **+1** to change its wind speed.
The limit is 0 to 240 km/h. An amber line and an asterisk mark each draft.
Restoring the original speed clears its draft. **Discard** clears all drafts,
including rows hidden by a filter. The chart, sorting and CSV export use
saved values until you apply the changes.

Choose **Review** to compare the before and after values. Page Up and
Page Down move between groups of eight. **Back** or Escape keeps the
drafts. **Apply all** saves changes on every page, including filtered
rows. **Undo** reverses the most recent batch and **Redo** reapplies it.
Starting another edit or closing the app clears that history. With the
grid focused, Ctrl+S, Ctrl+Z and Ctrl+Y review, undo and redo. Use Command
on macOS or the buttons if a browser reserves a shortcut.

![Signal Desk comparing the original and corrected wind at each station](assets/signal-desk-review.png)

Try the [nine-reading replay](../examples/lantern/signal_desk_review.json).
It sorts the measurements, checks both pages, saves, undoes and redoes.
Replays use temporary storage. Run without the replay to keep a real save.

```sh
rustv web --replay examples/lantern/signal_desk_review.json examples/lantern/signal_desk.rv -o review.html
```

The app stores one [versioned save](api/storage.md#save-only-if-the-record-is-current).
To try [competing edits](api/datagrid.md#compare-concurrent-edits),
open two native windows before saving anything. Select the same row in
both. Use **+1** in one window and **-1** in the other. Review and apply
each correction. The second window shows the original reading, your
change and the first window's saved value.

![Comparing a local wind correction with a saved reading in Signal Desk](assets/signal-desk-conflict.png)

Use **Keep mine** or **Use saved** for each disputed row. Go back with
Previous or Page Up to revise a choice. **Apply choices** becomes
available after the last answer. Cancel or Escape dismisses the
comparison without discarding your drafts. If the save changes again
before you confirm, review it again against the newer values.

Matching edits and changes to different rows combine automatically.
Undo restores just the values your window replaced. A removed, invalid
or newer-format save stays untouched. Browser tabs keep independent
snapshots. Use a single tab when editing in the browser.

## Inspect two sensor channels

[Trace Scope](../examples/lantern/trace_scope.rv) opens with two triangle waves. Follow the [board guide](boards.md#inspect-a-recording) to load your own capture, or build a browser copy with a [recorded session](../examples/lantern/trace_scope.json).

```sh
rustv run examples/lantern/trace_scope.rv
rustv web --replay examples/lantern/trace_scope.json examples/lantern/trace_scope.rv -o scope.html
```

| Action | Control |
| --- | --- |
| Read both raw inputs and the board clock | Move over the chart. Click to pin or release. Step with Left and Right. |
| Select a window | Drag across the overview strip, or click it to center on a sample. |
| Zoom and pan | Use the wheel or Up and Down. Drag the main chart to pan. Home fits the recording. |
| Inspect one channel | Choose A or B. Space advances to the next rise through 512 after the signal reaches 488 or lower. |
| Smooth the displayed samples | F toggles the low-pass filter. Each continuous run has its own filter history. |
| Copy visible raw readings | Press Ctrl+C or Command+C where clipboard access is available. |
| Cancel an import or reload the example | Escape discards unfinished text. D loads the demo. |

The horizontal axis counts sample pairs. A gap or a rate change starts another run. The summary follows the visible samples and the trigger count covers the recording. Filtering updates the summary and triggers. The cursor and CSV always use the original readings.

## Edit a chart in Tern Atlas

[Tern Atlas](../examples/lantern/tern_atlas.rv) is a small illustrated map editor. It uses [a desktop](api/ui.md#open-a-menu-or-dialog) for the menus, brush list and settings sheet. The canvas and tile palette have their own pointer handlers.

![Tern Atlas with the drawing tools beside an island map](assets/tern-atlas.png)

Use the Lantern SDK or compiled web export for the 1060 × 684 canvas. For a smaller example that fits the [Playground limits](playground.md#understand-the-browser-target), try [Paper](api/lantern.md#put-a-dialog-above-a-form).

```sh
rustv run examples/lantern/tern_atlas.rv
rustv web --replay examples/lantern/tern_atlas.json examples/lantern/tern_atlas.rv -o atlas.html
```

1. Choose **Pines** or press 4. Drag across the islands. A continuous drag draws a [line](api/grid.md) between samples, even when the pointer moves quickly. Escape cancels a stroke.
2. Switch **Brush** to **Fill area** to replace connected tiles of the same kind. **Pick a tile** samples a cell and switches back to the pencil.
3. Open **View**, type `du` to find Dusk and press Enter. Try the same change under **Chart settings**. Escape closes the list and a second Escape cancels the dialog.
4. Undo and redo with the toolbar or Ctrl+Z and Ctrl+Y. The editor keeps up to 64 [history entries](api/history.md). New charts, lighting changes and whole-map fills are reversible.
5. Choose **Save** or press Ctrl+S. The title, lighting and 176 cells share one [local save](api/storage.md). **Project** can restore the last save or the original islands.

In the replay, the **Chart settings** form holds a draft title while its lighting list is open. Test this in your own application by pressing and releasing over an underlying button. Use the popup and dialog state from **before** the input step to decide whether the canvas may receive the same click. The replay uses temporary storage.

## Mix a loop in nested panes

[Loop Room](../examples/lantern/loop_room.rv) is a six-voice step sequencer. Press **Play** and drag across the grid to add notes. Start a drag on a lit pad to erase. Each column lasts an eighth note. Click **Shift steps** to rotate the active loop by one column. Changing the loop length keeps the unused steps for later.

![A playing six-voice sequence with a mixer and fixed transport buttons](assets/loop-room.png)

```sh
rustv run examples/lantern/loop_room.rv
rustv web --replay examples/lantern/loop_room.json examples/lantern/loop_room.rv -o loop-room.html
```

Scroll inside the mixer for level, pitch, reverse playback and loop length. Hold Shift over the voice levels and turn the wheel, or drag their horizontal thumb. Tab through the fields to bring each one into view. The note grid and transport stay in place. Press **Save loop** with an empty name to see validation move focus to the name. **Revert** restores both the saved settings and the note grid. The [recording](../examples/lantern/loop_room.json) uses isolated storage.

On a clipboard-enabled desktop, click outside the name field and press Ctrl+C or Command+C to copy the active notes as a [Lantern score](api/music.md). This copies the pitches and rests in playback order. Set the score tempo to twice the displayed BPM to reproduce its eighth notes. Gain and note length belong to the mixer.

The app stores each column in six bits and gets note frequencies from `music.frequency`. It follows [a beat clock](api/lantern.md) and plays only the latest column after a slow frame. [A single view](api/ui.md#scroll-a-form) handles fixed controls and both scroll directions. See [the smaller window example](api/lantern.md#scroll-in-a-window) to try the view without a synthesizer.

## Change display settings during an edit

[Night Pass](../examples/lantern/night_pass.rv) draws a visitor ticket
beside an editable form. It runs locally. Issuing a pass only changes
the preview. No registration or personal data leaves the window.

```sh
build/lantern-standalone/rustv run examples/lantern/night_pass.rv
```

1. Press Enter with the name empty. Type a visitor name in the focused field.
2. Press Tab to reach the arrival time and Right to move to the next slot.
3. Tab to **Text size** and press Right twice. The controls grow to 200%.
   The form scrolls to keep the focused control visible.
4. Tab to **Colors** and choose **High contrast**. Tab to **Reduce motion**
   and press Space to stop the moving light.
5. Tab to **Issue pass** and press Enter. Editing the name or time returns
   the ticket to preview mode.

The display controls use ordinary [form fields](api/forms.md). Read
`ui.action` before reflow. When a preference changes, use
[`ui.resize_form`](api/ui.md#scale-a-form) to preserve the draft and
selection. Use the same display for [Lantern input and painting](api/lantern.md#draw-a-scaled-form).
The ticket sits outside that rectangle and can use a different scale.

With a web-enabled kit, package the [recorded walkthrough](../examples/lantern/night_pass.json)
into a standalone page.

```sh
rustv web --replay examples/lantern/night_pass.json examples/lantern/night_pass.rv -o night-pass.html
```

## Build a form with a live preview

[Print Studio](../examples/lantern/print_studio.rv) uses the seven field types from [forms](api/forms.md). A [panel](api/ui.md) keeps a selection and a focused field. The [Lantern adapter](api/lantern.md#edit-a-form-in-a-window) handles input and draws the controls. The application draws a print proof from the same form on each frame.

With a Lantern SDK, run `rustv run examples/lantern/print_studio.rv`. Change the ink set with a click near either end of its control. Drag the sun height or focus it and use the arrow keys. Use Tab and Shift+Tab to change fields. A missing title or invalid date prevents a save and focuses the first error. Revert restores the last saved edition. Save edition replaces the application's `edition` slot in the `rustv.print-studio` storage namespace. It contains the title, palette, settings, pickup date and notes in plain text.

**Undo** and **Redo** follow the last 24 edits across controls. Choose
**Keep draft** to save the current order and update the recovery copy
on each subsequent edit. The status line tells you whether it will survive
closing the app. The copy includes deleted text in the undo history.
Use sample data and keep secrets out of the notes.

Reopen Print Studio to continue. **Save edition** compares your changes
with the last published copy. If another editor changed the same field,
choose **Use mine** or **Use saved** for each disagreement. **Cancel**
returns to the draft. **Revert** reloads the published edition. A successful
save or revert stops recovery writes and clears your copy if it is still
current. The [draft API](api/forms.md#recover-unfinished-edits) also
works without a window.

### Open a draft file

In [Print Studio](../examples/lantern/print_studio.rv), choose **Draft file**
and **Save a copy**. The JSON contains edits, their original values and
the undo and redo history. When you open it, untouched controls take their
values from the latest local edition or from the form defaults. The file
leaves the published edition and other storage slots out. A desktop
build writes `print-studio-<id>.json` in the working directory. The name
changes with the contents. If the file cannot be written, the dialog reports
the problem and keeps your edits open. In a browser, choose the player's file download
button. Keep a private copy if you plan to close the tab.

1. Open that file or a [downloaded browser draft](lantern-web.md#save-across-tabs)
   in a text editor. A browser draft needs a Print Studio recovery slot
   created with **Keep draft**.
2. Choose **Draft file** and paste the JSON text. In the browser, use the
   text box under the game and press Enter. For a long file, send it in
   order in parts of at most 1,024 characters, using shorter parts for emoji.
3. Choose **Check draft**. Review the title and the number of undo and redo
   steps. Editing the pasted text requires another check.
4. **Open draft** replaces this window's working edits. **Cancel** leaves
   them alone. Neither changes the saved edition or the previous recovery
   slot. Choose **Keep draft** to store this copy, or **Save edition** to
   compare it with the latest saved values. Old conflict choices never
   carry over.

See [Inspect a downloaded draft](api/storage.md#inspect-a-downloaded-draft)
to add the same checks to your app.

Export the app and its [sample input](../examples/lantern/print_studio.json) to a single local web page with the Lantern Web component.

```sh
rustv web --replay examples/lantern/print_studio.json examples/lantern/print_studio.rv -o print-studio.html
```

Choose **Watch example** under replays. Playback uses isolated storage and ends on a blue print with the title *Morning ferry*. To adapt the layout to a resizable native window, recompute rectangles on `event.resized`. Pass the old panel, its model and the new controls to `ui.replace` to keep focus and clamp the selection.

## Draw with touch or a pen

[Turn the glass in Rose Window](index.html#play/rose). Drag with a mouse or finger, pinch to enlarge the flower and twist to rotate it. Press harder with a pen to widen the petals. On a laptop, choose **Replays → Watch example** to see a two-finger pinch and a pen stroke. [Read the example recording](tutorials/rose.json).

Try this smaller program. The dark circle follows the center of the active contacts. The gold dots mark the individual fingertips. A pinch changes the size of the dark circle.

```rustv playground id=touch-paint
use lantern;

fn paint(lantern.Frame page, lantern.Input event, f32 size) -> result<option<f32>> {
    let hand = lantern.gesture(event);
    let radius = clamp(size * hand.zoom, 6.0, 48.0);
    lantern.clear(page, 0x101932);
    if hand.count > 0 {
        lantern.circle(page, hand.x, hand.y, radius, 0x274773)?;
    }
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

### Read individual contacts

`lantern.contacts(event)` returns a list of `lantern.Contact` records for this update. Keep the `id` to follow the same tip as fingers come and go. The list index can change. The SDK uses temporary numbers for each stroke and discards hardware IDs.

| Fields | How to use them |
| --- | --- |
| `kind`, `id` | A touch or pen gets `"touch"` or `"pen"` and a positive ID. When there are no direct contacts, the left mouse button supplies one `"mouse"` contact with ID zero. |
| `x`, `y`, `dx`, `dy` | Position and accumulated motion in game pixels. The origin is the top left. A captured pointer can move outside the canvas. |
| `down`, `pressed`, `released` | Draw while held. Use `pressed` and `released` to start and end a stroke. A short tap can set both on the same tick. |
| `canceled` | A lost pointer or focus change can end a stroke without completing a tap. Discard the unfinished stroke. |
| `pressure` | A value from 0 to 1. A held mouse gives 0.5. Devices vary, so give a brush some width even at zero pressure. |
| `tilt_x`, `tilt_y` | Pen tilt in degrees from −90 to 90. Positive goes right and down. |
| `eraser`, `barrel` | The back of a stylus or its first side button. Availability depends on the device. |

The list holds at most 16 contacts, including final samples. A new stroke beyond that limit is ignored. Hovering leaves the list empty. Use `event.mouse_x` and `event.mouse_y` for the primary pointer position. A finger or pen may also generate a mouse click, so handle a stroke through one API.

### Pan, pinch and twist

`lantern.gesture(event)` returns a `lantern.Gesture` computed [in RustV](../native/lantern/gestures.rv). Use `count` to see how many contacts are down, `x` and `y` for their center and `dx` and `dy` to pan. Multiply your scale by `zoom` and add `rotation` to your angle in clockwise radians. Moving two fingers apart from 40 to 60 pixels gives `zoom = 1.5`. The first update after a finger joins or leaves gives zero movement and unit zoom, so the view stays put.

### Replay a stroke

A contact in a recording is held until its final sample. Include held tips in every row. Use `pressed` on the first row, `released` on the last and both `released` and `canceled` to interrupt a stroke. Use `kind` of `"touch"` (the default) or `"pen"`. The optional tilt fields in JSON are `tiltX` and `tiltY`. Repeating a row with `ticks` clears deltas and press edges and drops finished contacts after one update. Record mouse input with the top-level pointer fields.

```json
{"version":1,"frames":[
  {"contacts":[{"id":1,"kind":"pen","x":20,"y":30,"pressed":true,"pressure":0.4}]},
  {"ticks":8,"contacts":[{"id":1,"kind":"pen","x":32,"y":30,"dx":12,"pressure":0.8}]},
  {"contacts":[{"id":1,"kind":"pen","x":32,"y":30,"released":true}]}
]}
```

## Bind an action

Try [Sunskip](index.html#play/sunskip). Jump when the red cue appears, then press P to change the controller label. Press R and pick a new jump button, or press R again to restore all three defaults. The [example replay](../examples/lantern/sunskip.json) uses Space, a controller, a tap and a new binding to catch five rings.

Changing the jump key in Sunskip keeps the gamepad and touch bindings.
Use `lantern.rebind(controls, key)?` to do this for your own actions. For
movement, start with `lantern.move_bindings()` and [adapt the controls](api/lantern.md#adapt-movement-to-a-player).
The example switches sticks and uses two pressure thresholds so an unsteady
trigger squeeze still gives one boost.

[Star Ferry](index.html#play/ferry) turns around and sounds its horn on a key press, a controller button or a tap. Give that action a name in your update function and use the same controls to draw the prompt.

```rustv
let controls = ["Space", "South", "Tap"];
let horn = lantern.action(event, controls)?;
let hint = lantern.action_prompt(controls, "ps5")?;
if horn.pressed { print(hint); }
```

Press Space and keep holding it while you press the bottom controller button. The game prints `Space / Cross / Tap` once. Release Space and the action stays down until you release the controller. This avoids a second turn when a player switches devices.

| Field of `lantern.Button` | When to use it |
| --- | --- |
| `pressed` | Start a jump or confirm a menu choice once. A tap that begins and ends within one tick still counts. |
| `down` | Charge an ability or keep moving while any binding is held. |
| `released` | Release a charged jump when the last control comes up. A very short tap can set both `pressed` and `released`. |

For horizontal movement, bind each direction separately. `lantern.axis` returns −1, 0 or 1. Holding both sides cancels the movement.

```rustv
let left = lantern.action(event, ["Left", "A", "DpadLeft"])?;
let right = lantern.action(event, ["Right", "D", "DpadRight"])?;
let dx = lantern.axis(left, right) * 120.0 * event.dt;
```

Use the exact [key and pad names](../native/visual/replay_keys.rv) in a nonempty list. `Tap` covers a primary click or touch. `MouseRight` covers a secondary click. A misspelling returns an error. `lantern.control_kind(name)?` gives `"key"`, `"pad"` or `"pointer"`. The [model](sdl.md#map-a-controller) changes the labels of the four face buttons.

For a settings screen, start listening on the tick after the player selects a binding. Save the next value from `if let some(name) = lantern.first_pressed(event)`. Simultaneous presses use a stable order, with keys first, then controller buttons, then pointer buttons. Store the name itself and generate the displayed prompt from it.

## Steer with any input

Use `lantern.movement(event)` for top-down games. The arrow keys, WASD and D-pad share the same directions. Diagonals move at the same speed as horizontal movement. Digital input takes priority, so opposite keys cancel even if a stick is moving. With no keys or D-pad held, the left stick controls direction and speed. A radial dead zone of 0.18 filters drift.

```rustv
let direction = lantern.movement(event);
let travel = lantern.scale(direction, 140.0 * event.dt);
let next = lantern.add(position, travel);
```

`event.gamepad` tells you whether a controller is connected. Use `lantern.gamepad_down(event, "South")` for held buttons, `lantern.gamepad_pressed` for a press and `lantern.gamepad_released` for a release. Face buttons use physical positions. On a controller with an Xbox layout the bottom button is `South`. The [name list](../native/visual/gamepad.rv) includes all 26 physical buttons plus `LeftTrigger`, `RightTrigger` and four left stick directions such as `LeftStickUp`.

Choose a face button by position, then [get its printed label](sdl.md#map-a-controller) for the layout the player selected. For instance, `sdl.gamepad_label("switchpro", "South")?` returns `"B"`. Keep listening for `"South"` regardless of the label.

Use `lantern.gamepad_axis(event, "RightX")` for raw values. Stick axes run from −1 to 1. Triggers run from 0 to 1. The virtual trigger buttons activate at 0.5 and the stick directions at 0.55. Read both filtered axes at once with `lantern.left_stick(event, 0.2)` or `lantern.right_stick(event, 0.2)`. Missing inputs return zero or false.

```rustv
if lantern.gamepad_pressed(event, "South") {
    lantern.rumble(event, 0.15, 0.35, 80)?;
}
if lantern.pressed(event, "F11") {
    lantern.set_fullscreen(event, !event.fullscreen)?;
}
```

Rumble is best effort on supported devices. Set both strengths from 0 to 1 and the duration in milliseconds up to 5,000. Use `lantern.capture_mouse(event, true)` for relative motion and `lantern.set_text_input(event, true)` for typing. Read `event.captured` and `event.fullscreen` for the current state. Commands take effect after a successful callback.

## Give the game a sound

[Compose a melody in Moon Garden](index.html#play/garden) or make a [three-note door chime](lantern-music.md#make-a-door-chime). Use `lantern.note` for an instrument, `lantern.melody` for a score or `lantern.pcm` for raw recordings. All three create a `lantern.Sound` that you can reuse.

Before calling `lantern.run`, set `settings.audio = true;` to open the default audio device. Set `settings.volume` from 0 to 1. Leave audio off to run without a device. The following lines belong inside the frame callback.

```rustv
if event.audio && (event.left_pressed || lantern.pressed(event, "Space")) {
    lantern.tone(event, 660.0, 0.12, 0.25)?;
    lantern.tone(event, 990.0, 0.16, 0.12)?;
}
```

A tone takes frequency in hertz, seconds and gain. Calls in the same update overlap, which makes chords easy. Frequencies can range from 20 to 20,000. For percussion try `lantern.noise(event, 0.08, 0.2, 42)?;`. The last argument seeds the noise generator. Tones and noise use a fading envelope and accept up to two seconds with gain from 0 to 1.

For recorded sounds, decode once before the loop with `lantern.sound(wav_bytes)?`. It accepts mono and stereo WAV recordings, including 8-bit PCM, float, A-law, μ-law and ADPCM. `lantern.sound_seconds(sound)` gives the duration. [Try Loop Lab](index.html#play/loop) to hear a selection repeat. [Measure the levels, draw a waveform or export a selection](lantern-music.md#trim-a-clip) with `lantern.sound_info`, `lantern.waveform`, `lantern.sound_slice` and `lantern.sound_wav`. Store the resulting `lantern.Sound` in the game state. Each copy shares the decoded clip and keeps independent playback settings.

```rustv
let mut cue = state.chime;
cue.pan = -0.5;
cue.rate = 1.25;
cue.gain = 0.6;
let voice = lantern.play(event, cue)?;
```

Pan ranges from −1 on the left to 1 on the right. Gain ranges from 0 to 1 and playback rate from 0.25 to 4. Set `cue.looping = true;` before playing to repeat the clip. Store the returned `lantern.Voice` to check `lantern.playing(voice)` or call `lantern.stop(voice)`. Up to 32 clips can play at once. A one-shot clip continues when you discard the handle.

The playground and compiled web games advance playback by the elapsed game time on each update. A short update can carry part of a sample into the next update. Use `lantern.playing` to tell when a clip ends. Counting updates is unreliable when the frame time varies.

## Portable geometry

A record declaration such as
`struct Vec2(f32 x, f32 y);` defines a positional constructor and named
fields. A program using Lantern can construct `lantern.Vec2(3.0, 4.0)`
and pass it to `lantern.length`. The compiler checks field access and
distinguishes an application's records from the module's records even
when both declare identical fields.

With `lantern.Vec2`, use `normalize` for direction, `distance` to measure separation and `lerp` for interpolation. `move_toward(start, goal, step)` stops at the goal. `limit_length(velocity, speed)` caps the magnitude. `dead_zone(stick, radius)` filters a stick manually. `circles_touch(a, radius_a, b, radius_b)` includes points exactly on the boundary.

Use `lantern.Vec3(x, y, z)` to represent a position or direction. Add and subtract with `add3` and `sub3`. Scale a vector with `scale3`, or measure its length with `length3`. `normalize3` returns zero for lengths up to 0.000001. `lerp3(a, b, t)` follows the line from `a` to `b` and extrapolates when `t` falls outside 0 to 1. `dot3` and `cross` compute the scalar and vector products. `plane_new` normalizes the four plane coefficients when the normal is longer than 0.0001. Use `plane_distance` to evaluate a point against that plane.

[Project a grid in the browser](index.html#play/perspective). For native mesh transforms, rotations and fixed-step callbacks, see [embedding RustV in a game](embedded.md).

### Enter a player name

Set `window.text_input = true` before calling `lantern.run`. Start with
`lantern.TextEntry("", 0)` and keep the return value of
`lantern.edit_text(event, entry, 16)` for the next frame. [Try the name
field](api/lantern.md#edit-a-name) to see how to position a caret at the
end of the prefix. For several fields, give the input to the focused one
only. The playground and exported HTML show a **Game text** field while
text input is on. Use it with a phone keyboard, an input method or paste.
**Enter** sends the draft and a `"Return"` press to the game. Remember
that an input recording includes typed text. Replays hide the field.

### Scroll a world under a fixed score

Keep the world and the score in separate coordinate systems. Put the
player in the middle of the frame and draw a coin at its projected
location. The score stays eight pixels from the top left.

```rustv
let view = lantern.Camera2(player, lantern.center(page), 2.0, 0.0);
let pixel = lantern.world_to_screen(view, coin);
lantern.circle(page, pixel.x, pixel.y, 3.0 * view.zoom, 0xffd868)?;
lantern.text(page, 8.0, 8.0, 1, f"Score {score}", 0xffffff)?;
```

For picking, convert `lantern.pointer(event)` back with
`lantern.screen_to_world(view, point)` before testing a tile or a button
on the map. Test menus directly in frame pixels. [Try a pan, turn and zoom](api/lantern.md#keep-a-map-under-the-pointer)
and watch what happens to the point under the pointer. Then
[aim a telescope](lantern-sketch.md#aim-a-telescope) in a small game.

### Pick buttons and slide along walls

To handle several contacts in one frame, [slide or bounce](api/lantern.md#slide-or-bounce-through-a-frame)
with `lantern.move_rect(body, velocity, event.dt, walls, bounce)?`.
Keep the returned `body` and `velocity` for the next frame. A platform
character can use `bounce` of zero and check the returned `grounded` flag.

For adjacent buttons, [`lantern.rect_contains`](api/lantern.md#pick-a-button-on-a-shared-edge) counts a tap on the seam once. Use `lantern.circle_touches_rect` for a ball where touching either edge counts. Both helpers use `lantern.Rect2(x, y, width, height)`.

In a game, multiply velocity by `event.dt` to get the desired movement this frame. [Trace the whole movement](api/lantern.md#stop-a-sprite-at-a-thin-wall) with `lantern.sweep_rect` for a bouncing object. For a character, ask `lantern.clip_rect` how far it can move before an obstacle blocks each axis.

```rustv
let step = lantern.scale(velocity, event.dt);
let allowed = lantern.clip_rect(player, step, walls);
let next = lantern.translate_rect(player, allowed);
```

These calculations work without a window and in synchronous hosts. Try [Lily Lights](index.html#play/lily) and [follow a jump](lantern-sketch.md#jump-to-a-firefly) from a tap to the first contact with a lily pad.

### Draw a map from rows

[Dig for treasure in Pocket Cove](api/lantern.md#paint-a-tile-map).
Use `lantern.tile_map` to turn a few rows of numbers into scenery.
Draw the result with `lantern.draw_map`. Call `lantern.pick_map` with
`lantern.pointer(event)` to find out which tile the player touched.
Use the map’s `board` with the same grid tools as a puzzle or a path.

### Routes, collisions and mesh selections

If your game already has a [grid](api/grid.md), pass it to
[`lantern.routes_for`](api/lantern.md#trace-a-walk-on-a-board) with a goal and
a rule such as `|tile| tile == "#"`. Use `lantern.tile_path` to turn the
walk into points for a trail or an animation. Try changing the hedges
in [Honey Trail](lantern-sketch.md#map-a-garden).

With `use lantern;`, build a row-major obstacle list and call `routes_to`
once for each shared destination. A true entry blocks the cell. The
width must divide the number of cells and the goal must be open.

```rustv
use lantern;

fn main() -> result<unit> {
    let mut walls = [false; 25];
    for y in 0..4 { walls[y * 5 + 1] = true; }
    let goal = lantern.GridPoint(4, 0);
    let some(routes) = lantern.routes_to(5, walls, goal) else { return err("blocked goal"); };
    let start = lantern.GridPoint(0, 0);
    let some(distance) = lantern.grid_distance(routes, start) else { return err("no route"); };
    print(int_text(distance));
    return ok(());
}
```

This prints `12`. `grid_path(routes, start)` includes both endpoints.
`grid_next_step(routes, start)` checks up to four neighbors in east, west,
south, north order. An occupied starting cell can be left. Recompute the
field when the obstacle map changes.

Use `lantern.Aabb(low, high)` with two `Vec3` values to bound an actor.
`ray_aabb(bounds, origin, direction, limit)` returns the first ray parameter
inside the closed box. A unit direction gives distance in world units.
`sweep_aabb(actor, delta, wall)` returns an optional contact with `fraction`
in `0..=1` and outward `normal`. Initial overlap gives a zero normal.
`clip_aabb(actor, delta, walls)` returns the permitted displacement after
moving along X, Y and Z in order. A touching actor can slide along a wall.

For indexed geometry, pass the vertex count and a flat list of triangle
indices. An empty list selects consecutive triples of vertices.
`mesh_island(vertex_count, indices, face)` returns the sorted faces
connected by shared vertex indices. `mesh_vertices(vertex_count, indices,
faces)` returns the sorted unique vertices on valid selected faces.
Incomplete triples and out-of-range vertices are ignored.

## Textures and models

All SDK builds provide `image_rgba(width, height, data)?` to create an immutable texture from tightly packed row-major RGBA bytes. `image_from_pixels(width, height, values)?` takes a flat list of `0xRRGGBBAA` integers in the order returned by `image_pixel`. `image_bytes(texture)` returns the same layout, adding an opaque alpha byte for an RGB source. `decode_png(data)?` accepts PNG bytes and returns a recoverable error on malformed input. Use `image_width`, `image_height` and `image_pixel` to inspect a texture. Check bounds before reading a pixel.

The native module supports P3 and P6 PPM textures with
8-bit channels. File I/O and decoding run on a worker. The image shares
immutable pixel storage across tasks. Use `image_pixel` with `image_width`
and `image_height` to visit each point once.

Native `lantern.texture_load_png` reads single-image PNGs at every legal bit depth in
all five color formats, including Adam7 interlacing, palette and color-key transparency. It expands packed samples and retains the high byte of 16-bit samples. Its
bounded zlib/DEFLATE decoder is part of the Rust bootstrap runtime. Run
`python3 tests/library/png.py` for the native format and error-path checks.

Native Lantern programs can call `lantern.texture_encode_png(image)` for
encoded bytes or `lantern.texture_save_png(image, path)` to export a file.
The encoder writes 8-bit RGB or RGBA using stored DEFLATE blocks. Output
size is close to the raw pixel size. File export writes a temporary file in
the destination directory and renames it after the write succeeds.

### Use the engine codecs

The [LanternEngine](https://github.com/ktheindifferent/LanternEngine) desktop and WebAssembly builds include RustV codecs. For an imported engine project, load PNG bytes with `TextureAsset::from_embedded_png` or read a file with `TextureAsset::load_png`. Use `FrameCapture::encode_png` to export pixels. The engine's glTF importer also decodes JPEG and WebP textures. This importer is separate from the SDK's model helpers below.

The Linux engine supports glTF 2.0 scenes with embedded or external buffers, sparse accessors, normalized attributes, materials, skins and animations. Keep referenced assets beneath the model directory. The importer checks buffer ranges before reading attribute values.

Export triangle lists, strips or fans with explicit indices or vertices in
drawing order. The engine [expands strips and fans](https://github.com/ktheindifferent/LanternEngine/blob/a5d359f6054061b3ab3afc03e35290215f584ff9/docs/model_asset_packs.md)
before calculating missing normals. Points and lines still report an
unsupported mode. Use `GltfPrimitiveMode::from_gl_enum(tag)` to decode a
topology value and `mode.as_gl_enum()` to recover it. The default is
`Triangles`.

Engine projects matching primitive modes should replace `gltf::mesh::Mode` with `lantern_engine::GltfPrimitiveMode`. The engine no longer re-exports its old glTF dependency through the SDK. For browser games compiled with Emscripten, the engine calls WebGL 2 directly through its GLES interface.

Synchronous host projects that previously imported the engine's transitive `png` library need to switch to the texture and capture methods above. For fixed buffers, [`native.png_space`](api/native.md#load-and-save-png-images-without-a-heap) reports the output and work sizes before writing. [`native.photo_decode`](api/native.md#decode-jpeg-and-webp-in-caller-memory) handles JPEG and WebP in a caller-supplied pixel buffer.

Native Lantern can read dense FLOAT VEC3 position accessors from embedded
glTF 2.0 binary buffers. The decoder checks
buffer-view limits, offsets and stride before exposing a model. Run
`python3 tests/library/glb.py` with optional GLB paths to compare all position bytes
of the first primitive against an independent reader.

`lantern.model_triangle(asset, mesh, primitive, triangle)` resolves three
positions in source winding order. Native loading validates unsigned 8-, 16-
and 32-bit vertex indices against the position count. A primitive without an
index accessor uses consecutive vertices. `index_count` and `vertex_index`
expose the same element sequence for consumers that retain indexed geometry.

`lantern.model_uv` reads either of the first two texture-coordinate sets.
`lantern.model_color` returns RGBA vertex color. The importer handles
float and normalized unsigned integer channels and checks their counts
against the primitive's position count. Missing UVs default to zero and
missing color defaults to opaque white, matching Lantern's importer.

`lantern.model_base_texture(asset, mesh, primitive)` decodes the embedded PNG
assigned to a primitive's base-color material slot. `has_base_image` checks
whether the slot is present, and `base_uv_set` returns its texture-coordinate
set. The native wire-spool example loads geometry and its 2048 × 2048 albedo
texture through this path.
