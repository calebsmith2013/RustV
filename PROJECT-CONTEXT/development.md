# Development status

RustV 0.0.5-dev is in development on public main. RustV 0.0.4 is the stable release. The [changelog](../CHANGELOG.md) records user-facing changes. Use the source and tests for exact behavior. The [contributor instructions](../AGENTS.md) cover context updates and commits.

Keep the source preview in [the README](../README.md) separate from the stable install commands. At release time, move the tested features into the release overview and update the installer links and pins together.

## 0.0.5 goals

- Share semantic checks across the compiler and language server. Defer playground work until the language stabilizes. Cover unused functions, branches that never run, nested patterns, type inference and multiple diagnostics. Add methods, local and returned functions, parameter defaults and user-defined constraints.
- The [compiler bootstrap](architecture.md) now runs twelve RustV components synchronously. Keep the seed independent and compare all three stages with `make bootstrap-report`.
- The reference passed 2,000 calls with iteration, collections, typed data, Unicode, linear algebra, statistics, task cancellation, filesystem operations, HTTP and testing support.
- Native tools support linting, verified fixes, line coverage, LCOV export, named benchmark comparisons, checked project-wide rename and automatic project documentation. Recheck the 25% frontend target before release using [matching inputs and profiles](verification.md). Check incremental dependencies, output sizes and independent builds in separate directories.
- Verify 0.0.4 compatibility, offline installs, updates, native programs and compiled WebAssembly and all six portable SDKs. Use existing Lantern software for integration. New games and tutorials remain on hold.

## 0.0.4 verification

- [v0.0.4](https://github.com/ktheindifferent/RustV/tree/v0.0.4) points to `3131df7`. The [six-host build](https://github.com/ktheindifferent/RustV/actions/runs/49411740116) tested the portable SDKs and their matching Lantern components. The [Pages deployment](https://github.com/ktheindifferent/RustV/actions/runs/49442934705) used the same 1,118 files as the release manual.
- The language work covers tuples, generic aliases, partial type inference, explicit and named arguments, collection literals, value-producing loops, local `try` blocks and interpolation. Keep the language and standard library at the center of further work. New games and tutorials are on hold.
- [The inventory fixture](../tests/portable_language.rv) combines these features with typed JSON, ordered maps and callback patterns. [The installer tests](../tests/installers.py) run it natively and export HTML. [The component tests](../tests/lantern_component.py) compile it to WebAssembly. All targets should print `milk 00->04, tea 02->05`.
- [The verification guide](verification.md) covers cross-stage, browser and SDK checks. The release used six RustV compiler components. Native code generation still uses Rust.

## What works on main

| Area | Starting point | Implementation notes |
| --- | --- | --- |
| Projects | `rustv new`, `sources`, `fmt`, `test`, `watch`, `doctor`, `docs` and `update` | [Project selection, fixtures and installed tools](projects.md) |
| Language | Generic aliases, inferred and explicit type arguments, tuples and nested patterns. RustV parses types, statement forms and primary expressions. | [Compiler stages, seed and browser frontend](architecture.md) |
| Editors | `rustv lsp --stdio`, VS Code project tasks, a multi-file playground, traces, runnable exercises and a tile editor | [Editor and playground checks](editor.md) |
| Standard library | Collections, task channels, file streams, networking, cryptography, audio analysis, images, desktop integration and storage | [API registration, examples and tests](library.md) |
| Lantern | `rustv play --tests`, `rustv package`, scenes, gamepad profiles, collision response, lighting, particles and game saves | [Game APIs, Pearlight and replay comparisons](lantern.md) |
| Portable SDK | Package selection, offline extensions, mixed Rust and RustV programs, target packs and headless builds | [Portable linking and target verification](portable-linking.md) |

## Check the development workflow

From a source checkout, run `make compiler docs` and add the absolute path of `build/` to PATH. From the root, use the generated compiler to check an ordinary command-line program.

```sh
rustv doctor --quick
rustv run tests/portable_language.rv
rustv web --console --playground tests/portable_language.rv -o build/inventory.html
node tests/web_console.cjs build/rustv1
```

The HTML file can run offline. For the compiled runtime, build `make compiler-lantern-web` and run `node tests/web_console.cjs build/lantern-local/rustv1 --compiled`. Add `--browser` to either test with Playwright, Chromium and Firefox installed.

## Release boundaries

- [0.0.4](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.4) and the [GitHub Pages manual](https://ktheindifferent.github.io/RustV/) are the stable baseline for Linux, macOS and Windows on x86-64 and ARM64. Preview the development manual locally with `make docs`.
- Pin the [offline installer links](../README.md#install-rustv-offline), checksum list and online commands to the same release. At release time, `VERSION`, the importer manifest and lock, and both installers’ online and offline defaults must agree. Test the three stable downloads together using a temporary `HOME` on Unix or `-InstallRoot` and `-NoPath` on Windows. Check the installed `rustv1 --version` against the tag.
- The [native SDK workflow](../.github/workflows/portable-sdk.yml) builds a shared manual and exercises the installer on six hosts. A verification run does not publish a release or update Pages.
- Portable kits include the data libraries, Lantern core and the offline playground. `rustv sdk add lantern` installs matching native and compiled web targets on all six hosts. The [combined Linux SDK](../docs/lantern.md#use-the-linux-lantern-sdk) adds native and compiled web targets. Check [the engine pin and source inventories](architecture.md) when packaging them.
- `make vsix` produces a standalone extension with its own version number. Marketplace publication, version tags, release archives and Pages updates are separate release actions.
