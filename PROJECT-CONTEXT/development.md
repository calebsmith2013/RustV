# Development status

Public `main` develops `0.0.3-dev`. The [unreleased changelog](../CHANGELOG.md#003-dev--unreleased) records user-facing changes. Use the source and tests for exact behavior. The [contributor instructions](../AGENTS.md) cover context updates and commits.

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

- [0.0.2](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.2) and the [GitHub Pages manual](https://ktheindifferent.github.io/RustV/) are the stable baseline for Linux, macOS and Windows on x86-64 and ARM64. Preview the development manual locally with `make docs`.
- Pin the [offline installer links](../README.md#install-rustv-offline), checksum list and online commands to the same release. The scripts in `main` expect development kits for `--from` or `-From`. Test the three stable downloads together using a temporary `HOME` on Unix or `-InstallRoot` and `-NoPath` on Windows. Check the installed `rustv1 --version` against the tag.
- The [native SDK workflow](../.github/workflows/portable-sdk.yml) builds a shared manual and exercises the installer on six hosts. A verification run does not publish a release or update Pages.
- The offline playground runs Lantern games with the core SDK. Distribution of native and compiled web engine builds depends on the selected LanternEngine revision. Check [the packaging rules](architecture.md) and `tools/lantern_package.py` before including them. The engine license change is handled upstream.
- `make vsix` produces a local extension for testing. Marketplace publication, version tags, release archives and Pages updates are separate release actions.
