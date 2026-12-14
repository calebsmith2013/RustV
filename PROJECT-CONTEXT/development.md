# Development status

RustV 0.0.4-dev is in development on public main. RustV 0.0.3 is the release baseline. The [changelog](../CHANGELOG.md) records user-facing changes. Use the source and tests for exact behavior. The [contributor instructions](../AGENTS.md) cover context updates and commits.

## 0.0.4 goals

Use a playable multi-level game as an integration test from the beginner course through an offline export. Check saves, music, menus, animated movement and replay tests. Also test a non-game application.

- Share typed JSON and versioned saves across native, playground and WebAssembly. Extend collections, iteration, strings, file operations and async networking.
- Improve inference, patterns, reusable generics, diagnostics and compiler performance. Move more parsing and SDL logic to RustV and measure bootstrap coverage.
- Extend Lantern animation, scenes, physics, UI, tile editing, preview profiling, input restoration and replay checks.
- Improve templates, project locking, incremental builds, editor completions and debugging. Connect the offline language reference to editable examples and compatibility information.
- Verify optional components and compiled web exports on six hosts. Check native Windows and macOS support in their runners before advertising them. Keep stable installation links until release.

## What works on main

| Area | Starting point | Implementation notes |
| --- | --- | --- |
| Projects | `rustv new`, `sources`, `fmt`, `test`, `watch`, `doctor`, `docs` and `update` | [Project selection, fixtures and installed tools](projects.md) |
| Language | Local modules, generic bounds and pattern captures. RustV parses statement forms and primary expressions. | [Compiler stages, seed and browser frontend](architecture.md) |
| Editors | `rustv lsp --stdio`, VS Code project tasks, a multi-file playground, traces, runnable exercises and a tile editor | [Editor and playground checks](editor.md) |
| Standard library | Collections, task channels, file streams, networking, cryptography, audio analysis, images, desktop integration and storage | [API registration, examples and tests](library.md) |
| Lantern | `rustv play --tests`, `rustv package`, scenes, gamepad profiles, collision response, lighting, particles and game saves | [Game APIs, Pearlight and replay comparisons](lantern.md) |
| Portable SDK | Package selection, offline extensions, mixed Rust and RustV programs, target packs and headless builds | [Portable linking and target verification](portable-linking.md) |

## Check the development workflow

From a source checkout, run `make compiler docs` and add the absolute path of `build/` to PATH. Use a scratch folder for generated projects.

```sh
rustv doctor --quick
rustv new --lantern --template pearlight --with-demo --with-tests orchard
rustv test orchard
rustv play orchard --tests
```

Expect **2 passed** in the preview. Try [changing the harvest assertion](../docs/lantern-web.md#check-the-harvest-in-pearlight) in `orchard/harvest_test.rv`, restore it, then stop with Ctrl+C and run `rustv package orchard`. The exported page should contain the game, with its separate tests left in the project. See [verification](verification.md) for the longer checks. `make bootstrap-report` compares all three compiler stages. Native code generation still uses Rust.

## Release boundaries

- [0.0.3](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.3) and the [GitHub Pages manual](https://ktheindifferent.github.io/RustV/) are the stable baseline for Linux, macOS and Windows on x86-64 and ARM64. Preview the development manual locally with `make docs`.
- Pin the [offline installer links](../README.md#install-rustv-offline), checksum list and online commands to the same release. At release time, `VERSION`, the importer manifest and lock, and both installers’ online and offline defaults must agree. Test the three stable downloads together using a temporary `HOME` on Unix or `-InstallRoot` and `-NoPath` on Windows. Check the installed `rustv1 --version` against the tag.
- The [native SDK workflow](../.github/workflows/portable-sdk.yml) builds a shared manual and exercises the installer on six hosts. A verification run does not publish a release or update Pages.
- Portable kits include Lantern core and the offline playground. The [combined Linux SDK](../docs/lantern.md#use-the-linux-lantern-sdk) adds native and compiled web targets. Check [the engine pin and source inventories](architecture.md) when packaging them.
- `make vsix` produces a standalone extension with its own version number. Marketplace publication, version tags, release archives and Pages updates are separate release actions.
