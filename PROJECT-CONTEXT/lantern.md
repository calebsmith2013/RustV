# Lantern in RustV

## Renderer and device checks

`mk/playground.mk` lowers five native RustV fixtures from
`tests/programs/lantern/device/`. Preserve their sibling modules and
paths to generated renderer sources from `build/tests/lantern/`.
`make check-render-fixtures` checks SDL slices and polygon fills without
a game kit. The rectangle test covers both diagonals and every pair of
ordered bounds on each of two nine-coordinate grids. Keep the translated
contact probe in `lantern-bindings` for record and replay in
`tools/build_lantern.py`. Run `make check-lantern` for that check.

## Standalone game builds

`make developer-lantern` selects the Linux service and Git libraries,
adds `rustv-os` and `rustv-arduino`, and installs in `build/lantern-developer`.
Keep the profile in all three paths in `mk/lantern.mk` and
`tools/build_lantern.py`. The importer, visual archive and installed kit
each depend on the command libraries. Sharing a target would let a newer
archive from a different profile survive a switch back to an older kit.
`tools/command_profile.rv` checks the capability groups before the installer
selects a helper directory. `tools/lantern_commands.rv` compares the
staged inventory with the input.
`make check-developer-lantern` exercises that installer, verifies all 32
manifest files and runs `tests/programs/lantern/developer.rv` from the
checkout. Keep the Git fixture local. It uses a disposable signing key,
database, EFI application and Uno sketch.

`make developer-kit` stages [RustV Studio](studio.md) beside the compiler
and compiles an independent verifier for the combined installation.
Include the Studio MCP worker and its receipt. `tools/kit/prepare.rv`
matches the binary hash and byte count before indexing. The relocation
test uses `tests/sdk/studio_mcp.py` with an empty toolchain.
Keep the inventory in `tools/kit/catalog.rv` in sync with the installer
and use `tools/command_profile.rv` for the common packages. The build
checks the compiler identity, both engine pins and file hashes before
embedding the expected list. The copy must match it before publication.
Use `make check-developer-kit` for relocation and rejection checks.
`make developer-kit-manual` includes the generated site explicitly so
moving the installation cannot leave a link to the checkout. See
[the installer notes](../tools/kit/README.md) for the trust boundary.

`make compiler-lantern-standalone` links the command libraries and
`build/standalone-visual/librustv_lantern.rlib`, then stages the native
RustV-SDL and Lantern components in `build/lantern-standalone`.
`tools/lantern_commands.rv` copies a fixed file list, compares the staged
checksums with the command build and writes the relative SDK identity.
Keep the base list in sync with `STANDALONE_LIBS` in `mk/standalone.mk`.
Both installers use `tools/command-packages.txt` for the package files.
Keep their paths out of `sdk-deps.list` because the driver links only
requested packages. `tests/programs/lantern/sdk_profile.rv` verifies all
30 files including fourteen packages, the SQLite driver and the native project helper. No
host library manifest is needed. The standalone build uses its own
`build/standalone-native/{rustv1,rustv-import}` pair, including during
CMake configuration. Both compiler and helper identities feed the SDL
cache key. This keeps a previous full SDK importer out of the game kit.
See [the adapter builder](../tools/native/README.md) for the supported
commands, checks and limits.
Use `make check-lantern-standalone` for the installer, device, profile,
preview, forms and native scene checks. For a separate base check use
`make check-standalone-sdk`. Its driver must still reject Lantern imports.

The installed command profile admits a Lantern import only with both
the core and visual archives. See `compiler/{targets,entrypoints}.rv`
and `tests/contracts/compiler/{dispatch,entrypoints}.rv`. The game
keeps the parallel runtime even without an explicit child task.
Hosted packages and provider operations retain their individual checks.

## PNG fixtures

Run `python3 tests/sdk/lantern.py build/lantern-local` with a Lantern SDK. For the source
card and color study, keep checking chunk metadata, size and CRCs, then
compare all decoded RGBA bytes using `tests/programs/lantern/lantern_rgba.rv`. The PNG
writer can change row filters without changing a single pixel. Keep the
independent scanline hash for the unfiltered postcard.

## Main-thread callbacks

`native/visual/lantern.rv` keeps the SDL event loop on the calling thread.
Poll the frame future and save previews with `rustv_std::block_on_native`.
Callbacks may borrow the game state and need to run inside another
executor. The nested RustV driver restores its caller after each frame.
`tools/build_lantern.py` and `tools/build_lantern_component.py` link the
same binding without looking up a Tokio library. Run `make check-lantern`
and the callback test in `stdlib/tests/unit/children.rs`.

## Checking native rendering and sound

`make check-lantern` builds the exported Lantern Ink program and its pressure
and replay tests through the SDK. The first software frame matches on
x86-64 Linux, ARM64 Linux user-mode emulation and Win64 under Wine. Check captures
with `build/rustv1 run tests/programs/lantern/ink_capture.rv < ink.ppm`.
When changing the toolbar, inspect the image before updating its reference.
[Cross-compile the engine for Win64](../docs/lantern.md#target-win64) on
Linux with the GNU target. Keep the SDL import library beside its binding and
the DLL beside the executable. For the pinned engine the authoring and player
test suites passed under Wine with dummy SDL drivers. The virtual controller
tests run separately on Linux. Windows and Linux scalar sine functions can
round adjacent values differently. Recheck `math::waveform` when changing
the engine's clock or sound calculations. It tests the RustV phase samples
against the Linux reference bits and double precision on each host.

The native engine's `src/native/webgl/stream.rv` caps reused instance layouts
at twelve per mesh, keyed by byte offset. Keep draw order and instance
contents independent of this cache.

Run `python3 tools/contracts.py kernel.samples kernel.resampling --stage 2`
after refreshing SDL. The ARM64-specific kernels are callable on any host.
Their six-lobe scalar path uses the destination for partial sums, so test
overlaps with both input and coefficient buffers. In the upstream SDL tree
also compare native NEON and scalar output with the reference under QEMU.

## Engine and SDL revisions

The engine's `model_gltf` importer expands strips and fans into triangle
lists before normal generation. Check restart sentinels after sparse
overrides and charge both source and output storage. See
[the model pack guide](../docs/lantern.md#use-the-engine-codecs).
Run `python3 tests/sdk/lantern_lock.py stdlib/lantern` from RustV and
`cargo test --locked --features gltf-import model_gltf` from the engine
with its RustV toolchain. The SDK model helpers have a separate reader.

The engine pin includes the repeating-row RustV filter and opt-in desktop
composition. The input method hint must run before window creation on X11.
The preview belongs to the editor until commit, loss of focus or cancellation.
Use `Input::text_input()` for saved text. In the engine source run
`cargo test --locked --lib input_method` and the isolated `typed_events_reach`
command in `docs/rustv.md`. Exercise the four-tap reference with
`cargo test --locked --features rustv --lib repeated_and_sparse_rows`.
In the SDK run `python3 tests/sdk/lantern_lock.py stdlib/lantern` after
regenerating the lock. The graphics dependency graph and SDL pin did
not change for these features.

When a pin changes the pixel text face, `tools/lantern_fonts.rv`
renders all 98 glyphs of each style on a transparent Lantern frame.
Regenerate `playground/fonts.json` with
`python3 tools/lantern_fonts.py build/lantern-local`, inspect which
slots changed and repeat with `--check`. The browser indexes printable
ASCII from space to tilde, then bullet, check and square. Keep those
indices in sync with `playground/font.js`. Lantern now ships the three
Noto Sans Mono sizes with the license in its font directory. The engine
uses the RustV codec entry points for PNG, JPEG and WebP. The standalone
linker in `bootstrap/synchronous.rs` must only look up the SDL binding
beside the engine. Keep the separate asynchronous SDK PNG tests above.

The engine's RustV outline modules replace fontdue and ttf-parser. Keep
the compatibility notice in `docs/assets/fonts/LICENSE-fontdue.txt` equal to
the pinned engine's `assets/fonts/LICENSE-fontdue`. Check the sources with
`python3 tests/sdk/lantern_build.py stdlib/lantern`. The component and Linux
packagers use notices from the engine export. The web packager takes the
matching manual copy so the docs still build without submodules.

Refresh `web/Cargo.lock` after exporting the engine and generating the
web worker. Verify both the web and graphics locks with
`python3 tests/sdk/vendor_sources.py`. Keep the two independent
submodules outside the standard library Cargo workspace so checking a
source checkout uses its own lock.

The offline manual embeds both source locks. Keep `.lock` in the
source types accepted by `tools/build_docs.py`. Run `make docs` and
check the revision links in [the development build](../docs/lantern.md#build-the-development-sdk).

The authoritative repositories are [LanternEngine](https://github.com/ktheindifferent/LanternEngine) and [RustV-SDL](https://github.com/ktheindifferent/RustV-SDL). Use `git submodule update --init stdlib/lantern stdlib/rustv-sdl`. The engine compiles `src/native` with the importer and `src/rustv` with the synchronous compiler. Its web worker feature exposes the mixer queue and excludes the window storage provider. The legacy SDK bridge applies only to older overrides.

For an update, review the upstream commits, check out those commits inside the submodules and stage both paths. Run `python3 tools/game_sources.py` and stage `stdlib/lantern.lock`, `stdlib/sdl.lock` and `stdlib/sdl` together. The script reads the staged gitlinks and checks the engine commit’s `Cargo.lock` against `stdlib/vendor/graphics.lock` before changing either lock. New pins use the engine’s lock unchanged. `tools/build_lantern.py` adjusts dependency versions only for the two explicitly listed historical overrides. See `tests/sdk/lantern_lock.py`. The locks keep plain Git archives usable. The only repeated code is a read-only copy of the portable SDL functions and their notices for offline core builds. Make changes in RustV-SDL. The packaging tools reject a different snapshot, adapter or binding. `python3 tools/rustv_sdl.py --direct` checks the SDL inputs without compiling.

The SDL snapshot includes `port/README.md` and `port/src/README.md`
from RustV-SDL. Both files participate in the portable content digest.
Edit them in the SDL project. The contract runner copies these guides
and the licenses into measured builds, which verify the same lock offline.
Check the complete sources with `python3 tools/rustv_sdl.py --direct`
and run `python3 tests/sdk/sdl_sources.py` to verify rejection of altered
sources, guides, drivers and archive members.

The Linux SDK uses the full glibc profile. `tools/rustv_sdl.py` compares each embedded static object with the selected archive. The direct source digest covers `port`, `bindings` and both shell drivers. The Linux development SDK and archive include the matching copy under `sources/rustv-sdl/`. Keep both drivers executable. macOS and Windows still use the static upstream fallback.

For the pinned Linux engine `tools/build_lantern.py` uses `src/sdk_build.rv` with RustV-SDL's `SDL3-rustv`. It builds the engine with `rustv` and `gltf-import` without invoking Cargo. Keep the library cache keyed by the engine source manifest, compiler, importer, backend version, binding digest and SDL sources. `python3 tests/sdk/sdl_cache.py` checks two source changes and restoration with Cargo disabled. The Emscripten game renderer uses the engine's GLES interface.

`make compiler-lantern` installs the standard RustV record profile under
`build/lantern-local`. Rust hosts that still require Serde use
`make compiler-lantern-serde` with `build/serde-sdk` and
`build/lantern-serde`. Run `make check-lantern-serde` to test that path.
`make compiler-lantern-direct` uses the distinct `build/direct-sdk`
library set and installs `build/lantern-direct`. `tools/build_lantern.py`
checks the direct manifest, translates the paths in the library digests
to their installed locations and binds the visual library to that exact
set. The two profiles reuse engine and SDL archives and compatible Cargo
intermediates. The installed adapters have separate identities.
Keep the SDK directories separate. `make check-lantern-direct` checks
the relocated compiler, record codecs, demo startup, saved tables, SDL
and renderer. `tests/sdk/lantern_host.py` feeds both host profiles the
same settings edits, input and drawing operations.

The embedded motion example uses the same `examples/embedded/host.rv`
for the Lantern build and the independent caller. `make check-embedded-motion`
translates both native sources beside the emitted module, checks stdout and
runs the host test. The SDK test also exercises handwritten Rust hosts.
Keep the three RustV sources in the Linux kit and in [the embedded example](../docs/embedded.md).

Both engine profiles include the bounded RustV JSON codec. `make check-lantern` builds `tests/programs/lantern/checkpoint.rv` with the installed engine and tests a reopen, integer precision and rejected saves. `FileStorage` assumes a trusted directory. The engine's separate `--emscripten --player` build needs an Emscripten SDK and the wasm RustV-SDL archive. It provides the localStorage callback as an addressable data segment. A custom WebAssembly section with the same name cannot supply the pointer used at runtime.

The direct `web/sdk_build.rv` targets use the RustV comparison loop
compiled into the runtime. Both compiled workers include `native_core.rs`
in `web/runtime/lib.rv` because `json_scan.rs` imports its runtime.
The playground has a separate `playground_json.rs`. Building the playground
alone cannot check the console. Run `python3 tests/stages/module_targets.py`
and `python3 tools/build_console_component.py build/kit HOST` after the
portable SDK build. Keep the console kit at one library and the
game kit at three. `tools/build_web_frontend.py` checks the root dependency
lists before and after building. `tools/docs_licenses.py` uses the direct
game flag to retain the RustV-SDL declaration notice. Keep Cargo metadata
for older engine overrides that use the compatibility dependency graph.

The engine advertises `package.metadata.rustv.worker-builder = 1`. Its `--worker` mode builds RustV-SDL declarations without desktop objects, then compiles the `rustv-worker` player. Older overrides retain the locked Cargo path. After `make compiler-lantern-web` run `python3 tests/sdk/worker_build.py` for mismatched locks, extra dependencies and local paths. Use `make check-lantern-web` for game, audio, export and console comparisons.

The native game entry points in `bootstrap/game_host.rs` select `main.rv` for a standalone tree or `lib.rv` when combined with portable logic. `bootstrap/synchronous.rs` supplies the engine and SDL externs. `tests/sdk/lantern.py` covers both standalone forms and output protection. `tests/sdk/sdl_sources.py` covers changed declarations and stale archive members. `core/sdl/stamp.rv` uses the shared grid split for `sdl.nine_slice`. See `tests/programs/media/sdl.rv` and `tests/sdk/web_target.py`.

Keep the helpers copied by `tools/build_lantern.py` in sync with `SDK_HELPERS` in the Makefile. `tests/sdk/lantern_build.py` compares them with the originals. For an offline build from a submodule use `python3 tools/check_offline_build.py build/offline --lantern-dir stdlib/lantern`. This mounts the engine object store in a bare repository so the submodule's relative worktree path stays outside the sandbox.

The previous 8bc93fbc engine and ded1ef49 SDL pins passed the native checks, including the game startup paths, SDL declarations, sample tests and glyph comparison. Use `make check-lantern`. A test recording for each of Reef Roll and Tide Pool exercises the key named `Return`. Its host frame must match a Space press and differ from an idle tick. See `tests/sdk/lantern.py`, `examples/lantern/reef_roll.json` and `examples/lantern/tide_pool.json`.

## Android builds

The Android profiles in `stdlib/lantern/src/sdk_build.rv` consume the SDL
binding, link record, shared library and CMake record from a single ABI.
The direct SDK stages `tools/ActivityHandoff.java` and the Android activity
source directory from the SDL pin alongside `port` and `bindings`. Keep
`tools/rustv_sdl.py`, offline exports, source hashing and cache fixtures
on the same input list. The upstream SDL C library stays outside this
source distribution. `tests/sdk/sdl_sources.py` checks the nested paths,
including symbolic links above the Java directory.

Run `make check-lantern-direct`, then `python3 tests/sdk/sdl_cache.py` and
[build Lantern Ink](../docs/lantern.md#target-android) for each ABI. Run
the x86-64 APK on an emulator to exercise touch input and activity startup.
Check `aapt2 dump badging` for the higher native minimum from the two ABI
notes (22 for Lantern, at least 24 with `--test-loopback`).
A shell test can check native file workers but cannot supply the JNI
environment used by the Android JSON client. Device checks and Linux
JVM checks are separate. Hardware playback still needs device testing.

## Playback across updates

`core/audio/sound.rv` tracks the unconsumed tail of a worker buffer, fractional output frames at 44,100 Hz and an integer source frame with a separate phase per voice. Advance the window through silent updates too. Clamp only the prefix delivered now, since later events can still overlap the tail. The per-program WebAssembly instance owns the buffer and cursors. The compiled worker uses the engine's returned length. `tools/build_lantern_web.py` keeps the earlier ABI for archived engines.

Run `python3 tests/sdk/docs.py` to check the worker across consecutive frames. In `tests/browser/docs_worker.cjs` count each scheduled block of a burst through the end of its tail or the replay. Run `make check-lantern-web`. `tests/browser/web_target.cjs` checks the segment length against the actual stereo block before comparing workers. Garden update 151 and Ferry update 37 exposed one-frame rounding differences. `tests/browser/music.cjs` also checks per-update delivery and final voice state. `tests/contracts/kernel/playback.rv` covers silent ticks, partial consumption, sample rounding and split vs continuous playback.

## Native visual bindings

Desktop input methods opt in through `window.preedit` before SDL opens
a window. Native methods shadow the committed-only fallbacks in
`native/visual/lantern.rv` on the current engine. The installed contact
probe in `tests/programs/lantern/device/contacts_device.rv` sends an edit,
keeps it for an extra frame, checks the scaled SDL area and injects a
different commit during playback. The recording format stays unchanged.
It can include committed text and physical keys. The browser owns its
preview in the text box. The controller fixture in
`native/visual/gamepad.rv` keeps the default disabled and checks every
callback for unexpected preview events. Run `make check-lantern` with
the pinned engine and SDL sources to compile and exercise the fixture.

`native/lantern/panel.rv` measures the row in local coordinates before
clipping to a placement. Project both the visible rectangle and its
prefix to preserve fractional display edges. `lantern_effects.rv` checks
the pixels and model for a scrolled field, a second conversion and focus
loss. Run `make check-developer-lantern` or `make check-lantern` on Linux.

`native/visual/*.rv` are native RustV source modules. The [build rules](../mk/playground.mk)
lower them with `rustv-import --project lower` into `build/visual/`.
The desktop and web hosts use the same output. When refreshing a verified
SDK, use `make lantern-bindings` to generate the complete set of visual
sources together with the synchronous API, lighting and audio helpers. The Playground compiles
only the shared audio, lighting, polygon and replay helpers. The API index
reads type-first parameters directly from RustV. Generate the isolated
test interface from the matching lowered modules, including for portable
builds. Keep relative includes anchored to the output directory.
Run `python3 tools/standard_signatures.py`, `python3 tests/compiler/generated_sources.py`,
`make check-layout` and `make check-lantern`. The [source guide](../native/visual/README.md)
lists each host module.
The worker packaging test populates Playground, web and console locks.
Changing any one must break agreement with the locked provider. Run
`make compiler-lantern-web && python3 tests/sdk/worker_build.py`.

## Synchronous host

Edit `native/synchronous/{engine,canvas}.rv` for `use lantern engine;`.
A direct `rustc bootstrap/compiler.rs` build must emit callbacks before the
native importer exists. [Regenerate both projections](../bootstrap/lantern/README.md)
after an edit. `make check-engine-seed` checks those bytes on the normal and
direct SDK paths. Portable and full native packaging check them independently.
`tools/docs_api.py` reads the RustV sources for signatures. Run
`python3 tools/standard_signatures.py` and exercise the embedded examples
with `make compiler-lantern` and `python3 tests/sdk/lantern_host.py build/lantern-local`.

## Shared helpers

Small pure algorithms live in `core/lantern/lantern.rv` and `core/lantern/lantern_*.rv`. The native SDK builds
these files as one module. Register new files in `bootstrap/synchronous.rs`
for `emit-sync` and `--rust-host`, the compiler dependencies in `mk/inputs.mk`,
`tools/build_lantern_web.py` and `tools/build_docs.py`. In `worker_source`
place helpers using `Vec2` or `Vec3` with the files whose vector names are
qualified for the browser. Input and drawing helpers that need an engine
handle live under `native/lantern/*.rv`.

`tools/docs_api.py` discovers the signatures. Document each new call and
constructor with a runnable example in `docs/api/lantern.md` and add the
fields of new records to `docs/api-types.md`. The [manual](../docs/lantern.md)
links the examples to game development tasks.

Run `python3 tools/contracts.py lantern --stage 2 --cases 256` after
rebuilding the SDK. [RustV contracts](../docs/contract-tests.md#check-lantern-without-a-display)
cover the shared algorithms and asset access without an engine handle.
`tests/contracts/lantern/routes.rv` checks every direction against row
and column bounds. Keep the divisibility check in `grid_neighbor`. With
five cells and width three, moving east from index four used to return
the invalid index five.

## Scenes and movement

- `core/lantern/lantern_scene.rv` advances from caller-provided seconds so a replay
  and a live game follow the same clock. The switch happens at peak opacity.
  Preserve the time beyond the midpoint, including on frames longer than the
  transition. `entered` lasts until the next advance.
- `core/lantern/lantern_motion.rv` uses `sweep_rect` and resolves up to eight contacts.
  Preserve the time left at the cap. Use `rect_against` for both collision
  placement and floor support so a rounded fractional edge stays stable.
  Equal rounded fractions on the same axis select the nearer surface.
- `core/lantern/lantern_animation.rv` keeps sheet indices separate from textures. Carry time past one queued clip and handle long loops in constant time.
- `SceneStack` suspends clocks, including transition progress. Resuming clears the entry flag. `step_platformer` uses screen coordinates, a jump press and up to eight sweeps per tick. `tests/programs/lantern/animation.rv` and `tests/programs/lantern/platformer.rv` exercise these helpers in all three stages and the playground.
- Run `python3 tests/stages/scene_motion.py` after `make compiler build/rustv2`.
  It compares three native stages and synchronous emission, then checks
  256 trajectories against an independent model of a reflecting box.
  `tests/sdk/docs.py` runs the same RustV cases in the offline playground and
  `tests/sdk/installers.py` exercises the installed SDK on each host.

## Rigid bodies and scene queries

`core/physics/physics.rv` holds the public `std physics` API. Keep exports there for signature discovery. The two private files are compiled into the same module. `core/physics/physics_contacts.rv` clips the incident box edge to a reference face. In `core/physics/physics_solver.rv` solve both endpoint impulses together so symmetric resting stacks do not accumulate artificial spin. Angular and linear travel both limit each adaptive subdivision. A sorted merge of contacts retains sensor crossings within one display frame.

Run `python3 tools/contracts.py stdlib.physics` for the 360-tick stack, impacts, randomized separation tests, rays and joints. [Tide Pool](../docs/lantern.md#bank-a-pearl-through-the-reefs) uses the same shape dimensions for rendering and collisions. Run the example test and preview the final frame of `examples/lantern/tide_pool.json`. Expect all nine stars in five shots. A replay click needs `clicked`, even if the same tick also has both mouse button edges.

## Menus and tile maps

`native/lantern/menu.rv` uses a one-column `TileGrid` so a menu and its tap targets share rounded origins and half-open edges. `menu_step` accepts explicit actions to support custom bindings and headless tests. `tile_walls` in `native/lantern/board.rv` joins solid IDs on the same row. Recompute on edits, outside the frame loop. Run `build/rustv1 test tests/programs/lantern/lantern_menu.rv` for logic. The same file has a rendering entry point for `tests/sdk/docs.py`.

The [Linux Lantern SDK](../docs/lantern.md#build-the-development-sdk) builds two libraries before adding `librustv_visual.rlib` to `lantern-engine/` for the current pin. Keep the hash in the SDL library filename for the compiler's dependency lookup. `tests/sdk/lantern_build.py` checks this directory and the source revision. Keep shared-object handling for older engine builds. Run `make sdk-linux-lantern-web` for the installed lesson check.

## Route samples and Petal Post

`native/lantern/path.rv` builds a centripetal Catmull–Rom line with exact waypoint endpoints. Search the cumulative stops by binary search on every ride. Picking scans all segments and verifies the stored distances. Keep the projected point and vertex index separately. Short segments after a long run can share one `f32` distance. `tests/programs/lantern/paths.rv` checks the seam, repeated points, an interior crossing, round trips and that precision case. `python3 tests/sdk/docs.py` compares all 256 spline trials in eight independent browser runs. The native Lantern suite runs the same file without arguments for the full range.

`examples/lantern/petal_post.rv` uses a three-frame atlas from Finch. Keep `petal_post.rvat` and `petal_post.json` beside the source. The [game guide](../docs/lantern.md#deliver-mail-in-petal-post) has build and replay commands. Frame 521 opens Moon Orchard. Frame 781 shows all 19 letters home and three gold medals. Run `make check-lantern` to exercise the course at 10, 20 and 60 updates per second and compare split crossings.

## Sprite sheets

[Reef Roll](../docs/lantern.md#play-reef-roll) separates the atlas and
course logic from the Lantern texture, so the ordinary SDK can test the
six seeded courses without a renderer. Compare `build/lantern-local/rustv1 preview --replay examples/lantern/reef_roll.json --frame 165 examples/lantern/reef_roll.rv -o build/reef.png` with the completed
replay. Expect 18 found and one miss. The replay depends on the first
eight frames and their alpha masks. Align the hit box with the draw box.

Regenerate `examples/lantern/reef_roll.rvat` with [Cutline](../docs/web-forms.md#pack-sprites-in-cutline).
Keep the file beside the source in `SDK_GUIDES` and the Lantern package
list in `tools/package_backend.py`. `make check-lantern` runs the game tests.

## Image callbacks

`core/lantern/lantern_pattern.rv` implements `pattern` and `shade` in RustV. Keep
fragment callbacks in row order, read from the original image and check
the full integer before narrowing to RGBA. `bootstrap/parser.rs` records
the argument count and callback arity for each Lantern call that accepts
a named function or closure. Image callbacks require the asynchronous
runtime. Grid routing is also available to synchronous hosts.
Run `build/rustv1 run tests/programs/lantern/lantern_pattern.rv` and `tests/sdk/docs.py` for
ordering, alpha, captured images and the browser comparison.

## Particle effects

`core/lantern/lantern_burst.rv` defines both the one-shot burst and the steady
emitter. The shared RustV samplers in `core/lantern/lantern_sparks.rv` use the
seed and elapsed seconds. A stream staggers the slots over one lifetime
and selects a fresh path on each wrap. Keep this calculation independent
of frame rate, previous calls and rendering. The worker uses the compiled
samplers in `build/lantern_art.rs` and packs each trajectory into 20 bytes.
A continuous particle adds an RGB word and an f32 phase. See
`playground/wasm/bridge.rv` and `playground/sdk.js` for both ends of the format.

After rebuilding all three compilers, run `python3 tests/stages/scene_motion.py`
for `tests/programs/lantern/sparks.rv` on native and synchronous hosts. The browser checks
also run it. `tests/programs/lantern/lighting.rv` checks that invalid later particles leave
the whole frame alone and compares a lit scene across all three players.

## Lighting

`core/lantern/light_pass.rv` compiles with `emit-sync --slices` to `build/light_pass.rs`.
Both web players and the native window use the same RustV code. The
`native/visual/light_pass.rv` adapter operates on physical ARGB pixels. Keep logical
dimensions separate so a light stays centered on high-density windows.
`native/visual/lighting.rv` builds a table of five native words per light. The
browser uses the same layout in `playground/sdk.js` and `playground/wasm/bridge.rv`,
where worker RGBA bytes convert to and from ARGB. Validate all inputs before
drawing or selecting the target frame.

Run `make check-bootstrap` for the three-stage comparison and the independent
tests in `tests/programs/media/light_pass.rv`. `tests/programs/lantern/lighting.rv` checks full API behavior.
`tests/sdk/docs.py` and `tests/sdk/web_target.py` compare the resulting frame with
a native preview. See [verification](verification.md) for commands.

## Input

`native/lantern/controls.rv` implements remapping, movement profiles and
trigger thresholds in RustV. Keep `move_bindings` in step with `movement` in
`native/visual/gamepad.rv` and `playground/game.js`. A held digital control wins
even when opposite inputs cancel. `rebind` replaces one control family.
Use `trigger` with last frame's `down` value to avoid repeated presses.

Run `tests/programs/lantern/controls.rv` with `tests/programs/lantern/controls.json` via `tests/sdk/launch.py`.
`tests/browser/controls.cjs` shares the same tape across `tests/browser/docs_worker.cjs`
and `tests/browser/web_target.cjs`. Sunskip's longer replay also switches controller
labels and rebinds the jump key before completing all five jumps.

## Pearlight

`examples/lantern/pearlight.rv` is a complete starter and a playable
lesson. Keep `bootstrap/starters.rs` and `docs/tutorials/lessons.json` in
sync with the game and its input recording. The three groves draw one
background at a time. Drawing every sky on startup used most of the
worker's execution budget before a player could edit the game.

The recording in `examples/lantern/pearlight.json` spans 610 frames. Use
`rustv preview examples/lantern/pearlight.rv --replay examples/lantern/pearlight.json --frame 50 -o build/pear.png`
with the native engine for the manual image. `tests/browser/music.cjs` compares
every frame and stereo sample. Both browser workers run
`tests/browser/pearlight.cjs` with temporary input snapshots to check a lost
game, score publication, quick controller taps, restart and damaged data.
Recordings use the game's separate temporary score.

### Starter tests

`rustv new --lantern --with-tests` adds `flight_test.rv` to every template.
Each game beyond the default also includes one test of its own rules or
assets. Keep the RustV samples under `bootstrap/starter_tests/` and register
them beside the corresponding starter in `bootstrap/starters.rs`. The
live preview offers the same flight test when no cases exist. Run
`node tests/browser/lantern_starters.cjs` after `make docs compiler` to compare
native discovery with the browser worker across all starters. The shared
manual job uses the seed driver. Run `make -j3 docs build/rustv-import`
then `node tests/browser/lantern_starters.cjs build/rustv0` on a fresh checkout.
Listing tests reads each project's `RustV.toml` through the importer.

The [harvest test](../docs/lantern-web.md#check-the-harvest-in-pearlight)
uses the starter's own `quota` function. To reproduce the preview in
`docs/assets/lantern-tests.png`, create the project with
`rustv new --lantern --template pearlight --with-demo --with-tests orchard`
and run `rustv play orchard --tests`.
Editing only the expected total should rerun both tests without replacing
the game frame. Run `rustv test orchard` to check the same two cases
from the terminal. `tests/sdk/lantern_tests.py` exercises the preview sample,
the guide example and engine failures in core and portable SDKs.

A tap can return focus from the test panel and start Pearlight in the same
tick. Keep the pause on focus loss during play. `tests/browser/pearlight.cjs`
compares the first grove after a returning tap with a keyboard start in
the playground and the compiled web player.

## Two-channel scope

[Trace Scope](application-libraries.md#trace-scope) links a board recording
to Lantern. Replay `examples/lantern/trace_scope.json` with the adjacent
source to exercise zoom, selection, panning, filtering and edge navigation.

## Backends

`tools/package_backend.py` adds an adjacent `.json` replay for each
`examples/lantern/*.rv` in the Linux Lantern SDKs. The public lesson
manifest covers only some examples. Check the extracted Lantern Web
kit from its root with `./rustv web --replay examples/lantern/loop_room.json examples/lantern/loop_room.rv -o loop.html`.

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

Run `build/lantern-local/rustv1 run tests/programs/lantern/tiles.rv` with a Lantern SDK.
The manual and web checks exercise the same fixture. [Pocket Cove](../docs/api/lantern.md#paint-a-tile-map)
uses a second sprite palette to conceal treasure without changing its ID.

### Replay and browser messages

The raw compiled console accepts one `stdin` file of up to 8 MiB.
Use `{file: contents}` for text or `{bytes: n}` with exactly n raw bytes
immediately after the JSON header. `core/runtime/worker_messages.rv`
checks the file and shared argument budgets separately. Keep the transport
cap in `web/runtime/game.rv`. Byte reads can end inside a scalar, so check
UTF-8 before extracting a fragment from a binary or split line.
Run `python3 tools/contracts.py stdlib.state_files --stage 2 --cases 128`
and `node tests/browser/web_console.cjs build/rustv1 --compiled` with the
console component to exercise the cursor and the WebAssembly buffers.

The replay writer accepts captured records directly, so `core/runtime/replay_checks.rv` must enforce the reader's 32-bit contact IDs and 128 names per group even if the host exposes a larger key table. Run `python3 tools/contracts.py stdlib.state_files --stage 2 --replay 0` to check both limits and read back the largest accepted values.

The synchronous entry points in `stdlib/modules/json/typed.rv` call the RustV scanner and compact token writer used for typed JSON and snapshots. `core/runtime/replay_input.rv` and `core/runtime/replay_schema.rv` read named and positional replay records in order. Check for duplicate names after unescaping. Read each axis and pointer sample from the original decimal digits because converting from a rounded double can change a single. `core/runtime/replay_checks.rv` validates the samples and counts ticks without expanding holds. The compiled worker calls `_web_launch` and `_web_message` in `core/runtime/worker_messages.rv`. Console limits count UTF-8 bytes and separators. A pending reply clears its game on exit or error. `core/runtime/storage_output.rv` writes the same ordered slot map to a disk namespace and a browser snapshot. `core/runtime/replay_ticks.rv` calculates keyboard edges in two 64-bit words, infers pad transitions and separates the first tick of a compressed sample from its held state. Keep the previous device masks supplied by the engine. Run `python3 tools/contracts.py stdlib.state_files --stage 2`, including keys above bit 63 and controller removal. For each live WebAssembly step, call `_input_live` before advancing the game. Native and browser loops read and write the generated RustV sample directly. Device contact data uses a separate copyable structure. Preserve `tests/programs/formats/replay_reference.rv` as a version 1 compatibility fixture. `_frame_record` in `core/runtime/replay_output.rv` validates it before writing any bytes. Preserve explicit false focus, required contact coordinates, single-precision decimal spelling and the original sparse field order. `native/visual/replay_format.rv` connects to the generated types without a Serde dependency in the game binding. Run `python3 tools/contracts.py stdlib.state_files --stage 2` for input trials, `python3 tests/library/json_snapshots.py` for native playback and `make check-docs` for the browser. The playground reads the same schema directly and `playground/wasm/replay.rv` emits sparse rows, including explicit zero durations and false focus. The native engine and manual share `native/visual/replay_keys.rv`. Keep its order stable because input masks use array indexes. Run `echo "[]" | node tests/browser/docs_worker.cjs` after rebuilding the worker and WebAssembly frontend to check duplicate keys, nested errors and the exact 2 MiB boundary. `playground/replay.js` can reject long strings before allocation. Since UTF-16 length undercounts some UTF-8 strings, also enforce the byte limit before copying into WebAssembly and validate tick counts, keys and contacts after parsing. `native/visual/replay.rv` prepares each frame separately so the recording limit can never split a JSON record. `web/runtime/game.rv` uses the same path for worker messages, including console input and changed saves. The playground uses `playground/wasm/wire.rv` for positional SDK calls. It parses requests with `json.parse_bytes` and sends each typed reply directly to the bounded RustV token writer. Only the completed outer reply yields a `Frame`. Compose inner IDs and byte counts with `save_index` and `store_bytes` to avoid overwriting a reply midway through a call. The 3 MiB limit applies to each complete envelope including escaping. Keep the ordered key pairs and original decimal digits in `playground/wasm/json_input.rv` until the VM knows the destination type. The default native SDK and custom kits with `--data-libs` use Serde visitors. Compiled web programs and base portable kits bind RustV fields with `stdlib/modules/json/record_binding.rv`. Use `node tests/browser/typed_json.cjs build` for native and WebAssembly parity. Run `python3 tests/library/json_snapshots.py` to compare old and new readers and exercise malformed input.
