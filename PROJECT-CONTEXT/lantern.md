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
- Run `python3 tests/scene_motion.py` after `make compiler build/rustv2`.
  It compares three native stages and synchronous emission, then checks
  256 trajectories against an independent model of a reflecting box.
  `tests/docs.py` runs the same RustV cases in the offline playground and
  `tests/installers.py` exercises the installed SDK on each host.

## Backends

See [architecture](architecture.md) for the engine package boundary and
[verification](verification.md) for build prerequisites. Use an isolated
local engine SDK for native preview and compiled WebAssembly checks. Keep
the portable core and offline playground usable without a window library.
