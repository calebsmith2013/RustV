# Lantern in RustV

## Shared helpers

Small pure algorithms live in `core/lantern*.rv`. The native SDK builds
these files as one module. Register new files in `bootstrap/synchronous.rs`
for `emit-sync` and `--rust-host`, the Makefile compiler dependencies,
`tools/build_lantern_web.py` and `tools/build_docs.py`. In `worker_source`
place helpers using `Vec2` or `Vec3` with the files whose vector names are
qualified for the browser. Input and drawing helpers that need an engine
handle live under `native/lantern/*.rv`.

`tools/docs_api.py` discovers the signatures. Document each new call and
constructor with a runnable example in `docs/api/lantern.md` and add the
fields of new records to `docs/api-types.md`. The [manual](../docs/lantern.md)
links the examples to game development tasks.

## Scenes and movement

- `core/lantern_scene.rv` advances from caller-provided seconds so a replay
  and a live game follow the same clock. The switch happens at peak opacity.
  Preserve the time beyond the midpoint, including on frames longer than the
  transition. `entered` lasts until the next advance.
- `core/lantern_motion.rv` uses `sweep_rect` and resolves up to eight contacts.
  Preserve the time left at the cap. Use `rect_against` for both collision
  placement and floor support so a rounded fractional edge stays stable.
  Equal rounded fractions on the same axis select the nearer surface.
- `core/lantern_animation.rv` keeps sheet indices separate from textures. Carry time past one queued clip and handle long loops in constant time.
- `SceneStack` suspends clocks, including transition progress. Resuming clears the entry flag. `step_platformer` uses screen coordinates, a jump press and up to eight sweeps per tick. `tests/animation.rv` and `tests/platformer.rv` exercise these helpers in all three stages and the playground.
- Run `python3 tests/scene_motion.py` after `make compiler build/rustv2`.
  It compares three native stages and synchronous emission, then checks
  256 trajectories against an independent model of a reflecting box.
  `tests/docs.py` runs the same RustV cases in the offline playground and
  `tests/installers.py` exercises the installed SDK on each host.

## Menus and tile maps

`native/lantern/menu.rv` uses a one-column `TileGrid` so a menu and its tap targets share rounded origins and half-open edges. `menu_step` accepts explicit actions to support custom bindings and headless tests. `tile_walls` in `native/lantern/board.rv` joins solid IDs on the same row. Recompute on edits, outside the frame loop. Run `build/rustv1 test tests/lantern_menu.rv` for logic. The same file has a rendering entry point for `tests/docs.py`.

## Image callbacks

`core/lantern_pattern.rv` implements `pattern` and `shade` in RustV. Keep
fragment callbacks in row order, read from the original image and check
the full integer before narrowing to RGBA. `bootstrap/parser.rs` records
the argument count and callback arity for each Lantern call that accepts
a named function or closure. Image callbacks require the asynchronous
runtime. Grid routing is also available to synchronous hosts.
Run `build/rustv1 run tests/lantern_pattern.rv` and `tests/docs.py` for
ordering, alpha, captured images and the browser comparison.

## Particle effects

`core/lantern_burst.rv` defines both the one-shot burst and the steady
emitter. The shared RustV samplers in `core/lantern_sparks.rv` use the
seed and elapsed seconds. A stream staggers the slots over one lifetime
and selects a fresh path on each wrap. Keep this calculation independent
of frame rate, previous calls and rendering. The worker uses the compiled
samplers in `build/lantern_art.rs` and packs each trajectory into 20 bytes.
A continuous particle adds an RGB word and an f32 phase. See
`playground/bridge.rs` and `playground/sdk.js` for both ends of the format.

After rebuilding all three compilers, run `python3 tests/scene_motion.py`
for `tests/sparks.rv` on native and synchronous hosts. The browser checks
also run it. `tests/lighting.rv` checks that invalid later particles leave
the whole frame alone and compares a lit scene across all three players.

## Lighting

`core/light_pass.rv` compiles with `emit-sync --slices` to `build/light_pass.rs`.
Both web players and the native window use the same RustV code. The
`native/light_pass.rs` adapter operates on physical ARGB pixels. Keep logical
dimensions separate so a light stays centered on high-density windows.
`native/lighting.rs` builds a table of five native words per light. The
browser uses the same layout in `playground/sdk.js` and `playground/bridge.rs`,
where worker RGBA bytes convert to and from ARGB. Validate all inputs before
drawing or selecting the target frame.

Run `make check-bootstrap` for the three-stage comparison and the independent
tests in `tests/light_pass.rs`. `tests/lighting.rv` checks full API behavior.
`tests/docs.py` and `tests/web_target.py` compare the resulting frame with
a native preview. See [verification](verification.md) for commands.

## Input

`native/lantern/controls.rv` implements remapping, movement profiles and
trigger thresholds in RustV. Keep `move_bindings` in step with `movement` in
`native/gamepad.rs` and `playground/game.js`. A held digital control wins
even when opposite inputs cancel. `rebind` replaces one control family.
Use `trigger` with last frame's `down` value to avoid repeated presses.

Run `tests/controls.rv` with `tests/controls.json` via `tests/launch.py`.
`tests/controls.cjs` shares the same tape across `tests/docs_worker.cjs`
and `tests/web_target.cjs`. Sunskip's longer replay also switches controller
labels and rebinds the jump key before completing all five jumps.

## Pearlight

`examples/lantern/pearlight.rv` is a complete starter and a playable
lesson. Keep `bootstrap/starters.rs` and `docs/tutorials/lessons.json` in
sync with the game and its input recording. The three groves draw one
background at a time. Drawing every sky on startup used most of the
worker's execution budget before a player could edit the game.

The recording in `examples/lantern/pearlight.json` spans 610 frames. Use
`rustv preview examples/lantern/pearlight.rv --replay examples/lantern/pearlight.json --frame 50 -o build/pear.png`
with the native engine for the manual image. `tests/music.cjs` compares
every frame and stereo sample. Both browser workers run
`tests/pearlight.cjs` with temporary input snapshots to check a lost
game, score publication, quick controller taps, restart and damaged data.
Recordings use the game's separate temporary score.

### Starter tests

`rustv new --lantern --with-tests` adds `flight_test.rv` to every template.
Each game beyond the default also includes one test of its own rules or
assets. Keep the RustV samples under `bootstrap/starter_tests/` and register
them beside the corresponding starter in `bootstrap/starters.rs`. The
live preview offers the same flight test when no cases exist. Run
`node tests/lantern_starters.cjs` after `make docs compiler` to compare
native discovery with the browser worker across all starters. The shared
manual job uses the seed driver. Run `make -j3 docs build/rustv-import`
then `node tests/lantern_starters.cjs build/rustv0` on a fresh checkout.
Listing tests reads each project's `RustV.toml` through the importer.

The [harvest test](../docs/lantern-web.md#check-the-harvest-in-pearlight)
uses the starter's own `quota` function. To reproduce the preview in
`docs/assets/lantern-tests.png`, create the project with
`rustv new --lantern --template pearlight --with-demo --with-tests orchard`
and run `rustv play orchard --tests`.
Editing only the expected total should rerun both tests without replacing
the game frame. Run `rustv test orchard` to check the same two cases
from the terminal. `tests/lantern_tests.py` exercises the preview sample,
the guide example and engine failures in core and portable SDKs.

A tap can return focus from the test panel and start Pearlight in the same
tick. Keep the pause on focus loss during play. `tests/pearlight.cjs`
compares the first grove after a returning tap with a keyboard start in
the playground and the compiled web player.

## Backends

See [architecture](architecture.md) for the engine package boundary and
[verification](verification.md) for build prerequisites. Use an isolated
local engine SDK for native preview and compiled WebAssembly checks. Keep
the portable core and offline playground usable without a window library.

## Tile maps

`native/lantern/board.rv` gives a `TileMap` the same one-based sprite
IDs as `draw_tiles`. Zero leaves any earlier layer visible, and a hit on
that cell still returns a tile. Keep the layout and the underlying
`grid.Grid<int>` accessible for routing, collision checks and changing a
palette. Check the dimensions before delegating to `draw_tiles`, since
a transposed board can have the expected number of cells.

Run `build/lantern-local/rustv1 run tests/tiles.rv` with a Lantern SDK.
The manual and web checks exercise the same fixture. [Pocket Cove](../docs/api/lantern.md#paint-a-tile-map)
uses a second sprite palette to conceal treasure without changing its ID.
