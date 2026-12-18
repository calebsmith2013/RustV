# RustV

RustV is an experimental async-first programming language with a first-party core library. The compiler builds native executables from one or more `.rv` files. Every function can suspend. A plain call waits for its result, and `spawn` starts a child task that the enclosing function joins on normal return.

[RustV 0.0.7](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.7) is available for Linux, macOS and Windows on x86-64 and ARM64. [Install the SDK](#install-rustv-with-one-command), [try the playground](https://ktheindifferent.github.io/RustV/) or [read the changelog](CHANGELOG.md). RustV’s compiler and original SDK code are [GPL-3.0-only](LICENSE). Bundled third-party components retain their own licenses.

## New in 0.0.7

- Give records and enums [methods](docs/language.md#methods-on-records-and-enums). Use [generic traits](docs/language.md#generic-traits), [associated types](docs/language.md#associated-types) and [`where` clauses](docs/language.md#where-clauses) to describe the values a function accepts.
- Work with [fixed-width integers](docs/language.md#fixed-width-integers), [fixed-size arrays](docs/language.md#fixed-size-arrays) and [typed binary records](docs/api/binary.md#describe-a-fixed-record). Use [`defer`](docs/language.md#run-cleanup-on-block-exit) to schedule cleanup on scope exit.
- Keep keys in insertion order with [hash maps and sets](docs/api/collections.md#keep-keys-in-insertion-order), process [buffered streams](docs/api/streams.md) and run [parallel iterators](docs/api/parallel.md) on native workers.
- Find several errors in one pass with `rustv check --fast`. [Watch for edits](docs/toolchain.md#watch-for-changes) to recheck affected functions as you work.

This release includes the 0.0.5 and 0.0.6 development snapshots. [Compare RustV with Rust and C](docs/capabilities.md) and check which features each target supports.

## Try RustV

After [installing the SDK](#install-rustv-with-one-command), open a new terminal. Create a project, run it, then check its files and the active toolchain.

```sh
rustv new hello
rustv run hello
rustv sources hello
rustv fmt --check hello
rustv doctor
```

The SDK provides both `rustv` and `rustv1`. See [RustV projects](docs/toolchain.md#rustv-projects) for local dependencies, formatting and tests. Use [the SDK commands](docs/portable-sdk.md#manage-the-sdk) to open the offline manual or check for updates.

To make a game, use the portable SDK with its offline manual. From a source checkout, run `make compiler docs` and add the absolute path to `build/` to PATH first.

```sh
rustv new --lantern --with-tests mygame
cd mygame
rustv test
rustv play --tests
```

Fly with the arrow keys. Edit `main.rv` and save to reload the game. [Try changing the movement test](docs/lantern-web.md#test-movement-while-the-game-runs) in `flight_test.rv` while you play. Choose **Inspect** to check frame timing and sample colors. Press Ctrl+C, then run [`rustv package`](docs/lantern-web.md#preview-a-game-while-you-edit) to create `.rustv/dist/mygame.html`.

For a complete game, run `rustv new --lantern --template pearlight --with-demo --with-tests orchard`, then `rustv play orchard --tests`. [Check the harvest](docs/lantern-web.md#check-the-harvest-in-pearlight) or watch the recorded perfect run.

For a short [practice project](docs/toolchain.md#start-a-practice-project), use the same portable SDK and offline manual. Run `rustv new --exercise fares tickets`, then `rustv test tickets`. The starter gets some fares wrong. Edit `tickets/main.rv` until all seven tests pass. See the other exercises with `rustv new --exercise --list`.

## Install RustV with one command

**One command installs the RustV compiler and portable SDK**, including Lantern core, the offline manual and playground, SQLite, loopback HTTP and host metrics. The installer selects the x86-64 or ARM64 download for your system and checks it against the release's `SHA256SUMS`.

If `rustc` or `cargo` is missing or fails its version check, the installer also puts the SDK's bundled Rust toolchain on PATH. A working Rust installation keeps its place. RustV itself always uses the matching compiler in the SDK.

**Linux, macOS or WSL** — run in a terminal.

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/ktheindifferent/RustV/v0.0.7/install.sh | sh
```

**Windows** — run in PowerShell.

```powershell
& ([scriptblock]::Create((Invoke-RestMethod 'https://raw.githubusercontent.com/ktheindifferent/RustV/v0.0.7/install.ps1')))
```

Open a new terminal and check `rustv --version`, `rustc --version` and `cargo --version`. Run `rustv docs` to open the offline manual.

For native Lantern windows and compiled WebAssembly, run [`rustv sdk add lantern`](docs/portable-sdk.md#add-lantern-to-a-release-kit) after installation. To include it in the original command, replace the final `| sh` with `| sh -s -- --lantern` on Unix or append ` -Lantern` on Windows. Run `rustv sdk verify lantern` to check the installation offline.

Native builds use a system linker. Install a C compiler on Linux, Command Line Tools on macOS or the Visual Studio C++ Build Tools for your architecture on Windows. The offline playground runs in a browser.

Already using the 0.0.4 portable SDK? Run `rustv update --check` to see the available version. Use `rustv update` for the base SDK or `rustv update --lantern` to include native Lantern and compiled WebAssembly. Open a new terminal and run `rustv doctor` to check the active tools. See [offline updates](docs/portable-sdk.md#manage-the-sdk) and the [migration notes](CHANGELOG.md).

<details>
<summary>Optional standalone Rust installation with Rustup</summary>

The RustV installer already includes Rust and Cargo. To manage additional Rust versions or cross-compilation targets separately, install [Rustup](https://rust-lang.org/tools/install/).

**Linux, macOS or WSL**

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
```

**Windows PowerShell with WinGet**

```powershell
winget install --id Rustlang.Rustup --exact --source winget
```

Open a new terminal and check `rustc --version` and `cargo --version`.

</details>

## Install RustV offline

Save the [0.0.7 portable SDK for your platform](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.7), [SHA256SUMS](https://github.com/ktheindifferent/RustV/releases/download/v0.0.7/SHA256SUMS) and the matching installer below in one folder. Keep the archive compressed and run the command from that folder.

| System | Installer | Command |
| --- | --- | --- |
| Linux, macOS or WSL | [install.sh](https://github.com/ktheindifferent/RustV/releases/download/v0.0.7/install.sh) | `sh install.sh --from .` |
| Windows PowerShell | [install.ps1](https://github.com/ktheindifferent/RustV/releases/download/v0.0.7/install.ps1) | `.\install.ps1 -From .` |

For the [optional Lantern component](docs/portable-sdk.md#add-lantern-to-a-release-kit), place the matching `rustv-…-lantern.tar.gz` in the same folder and add `--lantern` on Unix or `-Lantern` on Windows.

The Unix installer links `rustv` and `rustv1` in `~/.local/bin` and adds that directory to your shell profile when needed. Windows adds the versioned directory under `%LOCALAPPDATA%\RustV` to your user PATH. Use `--no-path` or `-NoPath` to leave PATH alone.

## Learn RustV

[Open the RustV playground and manual](https://ktheindifferent.github.io/RustV/) or [browse the printable edition](https://ktheindifferent.github.io/RustV/read/).

Start with [your first program](docs/getting-started.md) and the [design principles](docs/principles.md). Run `make docs-toolchain` and `make docs` to build the [offline guides and browser playground](docs/README.md). Open `build/site/index.html` to try the lessons. The [CLI walkthrough](docs/cli.md) uses typed arguments, byte streams and hashing. The [LanternEngine guide](docs/lantern.md) covers the optional engine build, rendering and window callbacks.

Browse the [API guides by task](docs/api.md) and look up [types and fields](docs/api-types.md). In the built manual, choose **API index** and search for `archive.create` to [write a compressed archive](docs/api/archive.md), or search for `type:archive.Writer` to find every call that uses the writer.

[Work through a station report](docs/collections.md) to try ordered sets, nested patterns, record updates and the [`seq` module](docs/standard.md#working-with-sequences). Run the examples with the 0.0.7 compiler or its matching playground.

For an offline copy, extract `build/rustv-docs.zip`. Open `index.html` to
run examples, or `read/index.html` to [browse and print the manual](docs/README.md#read-and-print-offline)
with JavaScript disabled. Both editions include the API guides.

Try [a Lantern sketch](docs/lantern-sketch.md), [tune its colors and speed](docs/playground.md#tune-a-program)
or [animate a crab](docs/lantern-sketch.md#animate-a-pair-of-claws) in the sprite editor. Run `make lantern-starters` to build an
[offline game pack](docs/README.md#build-an-offline-game-pack) with the
playground, RustV sources, assets and sample replays.

With the one-line install, [make a playable HTML game](docs/lantern-web.md#export-from-the-terminal)
from any empty directory. Open `song.html` in your browser, enable sound
and tap the flowers to compose a loop.

```sh
rustv1 new --lantern --template garden song
rustv1 web --playground song -o song.html
```

For a source checkout, run `make compiler docs` first and use `build/rustv1` in both commands.

Every gallery project has a [starter](docs/lantern-sketch.md#pick-a-starter).
Run `build/rustv1 new --lantern --list` to pick one. For a game marked
`[demo]`, use [`--with-demo`](docs/lantern-web.md#include-a-demo) to get a
recording that you can replay after making changes.

To take both the compiler and the offline editor to another x86-64 Linux
machine, run `make sdk-linux-playground` after `make docs-toolchain`.
Extract `build/rustv-linux-playground-sdk.tar.gz` into one directory.
Open `site/index.html` to start drawing, or run the included `rustv1`
to [export a game from the terminal](docs/lantern-web.md#export-from-the-terminal).

## Choose a download

Get the archives and `SHA256SUMS` from [RustV 0.0.7](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.7). Choose the SDK for the machine that will run the compiler. Extract it into a directory of its own.

- **Browser** — open `index.html` from `rustv-docs.zip` to edit and run examples offline.
- **Windows, macOS and Linux** — a [portable SDK](docs/portable-sdk.md) includes the compiler, Rust backend, Cargo, Lantern core and [precompiled data libraries](docs/portable-sdk.md#precompile-data-libraries) for Rust hosts. Use the platform's C linker.
- **Linux x86-64** — the core, playground and full SDKs include their own linker. The playground edition also bundles the offline manual. The full edition adds desktop and document tools.
- **Linux x86-64 with LanternEngine** — [the Lantern SDK](https://github.com/ktheindifferent/RustV/releases/download/v0.0.7/rustv-linux-lantern-web-sdk.tar.gz) includes a linker, live browser previews, native windows and compiled WebAssembly export. [Try Pearlight on all three](docs/lantern.md#use-the-linux-lantern-sdk).

## Install the Linux SDK

Download `rustv-linux-full-sdk.tar.gz` and `SHA256SUMS` from **Releases** under `v0.0.7`. The full x86-64 Linux SDK includes the RustV compiler, backend, linker, runtime and the native tools for desktop, document and repository operations. Application builds can run with an empty `PATH`.

```sh
sha256sum --ignore-missing --check SHA256SUMS
export RUSTV_SDK="$HOME/.local/share/rustv/0.0.7"
mkdir -p "$RUSTV_SDK"
tar -xzf rustv-linux-full-sdk.tar.gz -C "$RUSTV_SDK"
"$RUSTV_SDK/rustv1" --version
printf '%s\n' 'fn main() { print("Hello, RustV!"); }' > hello.rv
"$RUSTV_SDK/rustv1" build hello.rv -o hello
./hello
```

Keep the SDK at its installation path while using the resulting executable. Multiple applications can share one installation. The smaller `rustv-linux-sdk.tar.gz` contains the compiler and precompiled standard library. Document conversion, desktop and bundled Git operations use the full SDK.

To build the full SDK from this working tree, run `make sdk-linux-full` and extract it into a separate directory. See the [build prerequisites](docs/toolchain.md#multi-file-applications-and-the-linux-sdk).

## Visual Studio Code and language servers

1. In VS Code 1.89 or newer, choose **Extensions → Install from VSIX** and select [RustV Language Tools 0.5.0](https://github.com/ktheindifferent/RustV/releases/download/v0.0.7/rustv-0.5.0.vsix). The [extension](.vscode/extensions/rustv) also runs from this checkout.
2. Install the portable SDK and restart VS Code so it can find `rustv` on PATH. For a source checkout, run `make compiler` and set `rustv.server.path` to the absolute path of `build/rustv1`. Syntax highlighting works without a compiler.
3. In a trusted workspace open [examples/modules/main.rv](examples/modules/main.rv), hover over `day.score`, press F12 to visit its declaration, or try **Format Document**. The editor checks unsaved changes. Use Quick Fix to accept a suggested name or import.

To start a game, open a trusted folder and choose **RustV: New Lantern Game** in the Command Palette. Try **Pearlight**, give it a new folder name and choose **Play with Tests**. The compiler adds the test files and a demo recording when available.

Choose **Run RustV Project** in the editor toolbar to run the project's tests. In a game project, choose **Play Lantern with Tests** to see each result as you edit. [Editor commands](.vscode/extensions/rustv/README.md#run-a-project)

Other editors can start [`rustv lsp --stdio`](docs/toolchain.md#editor-support) for `.rv` files. To build a standalone VSIX, install `@vscode/vsce`, run `make vsix` and choose **Install from VSIX** in VS Code.

## Build and run

For a smaller SDK on a native or cross target, see the
[portable SDK guide](docs/portable-sdk.md). One native compiler can
[build for multiple targets](docs/portable-sdk.md#build-for-several-targets-in-one-pass)
with precompiled libraries and an optional embedded Rust and Zig toolchain.
The full SDK instructions follow.

On Linux, install GNU Make 4.3+, Git, rustc and Cargo from the same toolchain, Python 3.11+, a C compiler, `ar`, pkg-config, and the libc, OpenSSL and ALSA development headers. From the repository root, run:

```sh
make compiler
build/rustv1 build examples/word_count.rv -o build/word_count
build/word_count "pear apple pear"
```

Expected output:

```text
apple,1
pear,2
```

The example uses a typed map, matches on missing values, and writes rows in key order. The SDK uses a [local mirror](stdlib/vendor/README.md) of pinned Rust dependencies. Once installed, the compiler builds standard-only applications offline by linking the precompiled host libraries.

`rustv1 build main.rs -o app` also accepts a subset of Rust, including `Option`, `Result`, native paths, byte slices, named structs and enums with payloads. For an incremental port, `rustv-import --function NAME file.rs` emits editable RustV with the selected function and its data types. [Supported Rust and translation examples](docs/rust-import.md)

To require precompiled dependencies, use `rustv1 build --sdk-only main.rv -o app`.
The compiler reports the location of any import that would switch the build to
Cargo. [SDK-only builds](docs/toolchain.md#requiring-precompiled-dependencies)

## Try another example

From the checkout, run the examples directly after `make compiler`. With the portable SDK installed, replace `build/rustv1` with `rustv` for the standalone `.rv` files. The external URL crate example needs the development compiler and Cargo. Pass program arguments after `--`.

| Source | What it demonstrates | Run from the repository root |
| --- | --- | --- |
| [Sensor peaks](examples/sensor_peaks.rv) | Compare fixed-size batches of `i16` and `u8` readings with one generic method | `build/rustv1 run examples/sensor_peaks.rv` |
| [Word count](examples/word_count.rv) | Unicode whitespace, maps, optional values and CSV | `build/rustv1 run examples/word_count.rv -- "pear apple pear"` |
| [Tasks](examples/tasks.rv) | Start a child while the parent continues | `build/rustv1 run examples/tasks.rv` |
| [Space budget](examples/space_budget.rv) | Linux space queries, error propagation and exit codes | `build/rustv1 run examples/space_budget.rv -- . 1000` |
| [Music catalog](examples/music_catalog.rv) | Decode a JSON record, resolve a media URL and emit CSV | `build/rustv1 run examples/music_catalog.rv` |
| [External URL crate](examples/rust_url/main.rv) | Call Rust directly with Cargo dependencies | `build/rustv1 run examples/rust_url/main.rv` |
| [WAV inventory](examples/wav_inventory.rv) | Report audio metadata for matching files | `build/rustv1 run examples/wav_inventory.rv -- "*.wav"` |
| [Movement](examples/movement.rv) | Advance an actor by half a second using Lantern vectors | `build/rustv1 run examples/movement.rv` |
| [Station report](examples/station_report.rv) | Filter readings, group stations and find missing entries | `build/rustv1 run examples/station_report.rv` |

Compare the [sensor output](docs/language.md#fixed-size-arrays) with your results. The [command-line recipes](docs/ports.md) show how to combine programs in a pipeline.

To try the [HTTP server](examples/server.rv), run `rustv run examples/server.rv` with the portable SDK or `build/rustv1 run examples/server.rv` after `make compiler`. It prints a loopback URL with an available port. In another terminal, run `curl` followed by that URL. Expect `Hello from RustV!` and the server to exit after one request. See [loopback HTTP](docs/local-http.md) for the portable package and [Serve a local route](docs/api/http.md#serve-a-local-route) for the full SDK.

## Language and core library

* [Data processing](docs/data.md) covers CSV dialects, streaming, random access, statistics and usage strings.
* [Command-line tools](docs/cli.md) explains typed arguments, streaming byte I/O and BLAKE3 in the portable SDK.
* [Color and palettes](docs/color.md) covers conversion, contrast, terminal swatches and LanternEngine gradients.
* [Identifiers](docs/identifiers.md) covers UUIDs, ULIDs, MongoDB ObjectIds, CUIDs and NanoIDs.
* [QR codes and images](docs/qr.md) demonstrates rendering, scanning and bitmap conversion.
* [Standard API](docs/standard.md) covers async tasks, channels, JSON, CSV, HTTP, URLs, XML, filesystem globs, logging, error chains, encoding and audio.
* [SQLite snapshots](docs/sqlite.md) and [loopback HTTP](docs/local-http.md) use precompiled SDK packages.
* [Native toolchain and Rust imports](docs/toolchain.md) covers SDK packaging, Cargo interoperability, bootstrap stages and benchmarks.
* [Language guide](docs/language.md) covers control flow, typed collections, optional values, [callbacks](docs/language.md#inline-callbacks), [generic functions](docs/language.md#generic-functions) and [generic records and enums](docs/language.md#generic-records-and-enums).
* [Undo and redo](docs/api/history.md) shows how to keep a bounded history of a drawing or any other RustV value.
* [System utilities](docs/system.md) covers recoverable errors, CLI arguments, filesystem statistics and exit codes.
* [RustV-SDL](docs/sdl.md) explains the RustV input, geometry, renderer, surface, rotation, color and audio code in the Lantern SDK.
* [Lantern gallery](docs/README.md#build-an-offline-game-pack) shows how to run the games beside editable RustV source and how to build the offline pack.
* [Sky Parade](docs/lantern-sketch.md#send-a-light-show) packs a light show into a short code. Try `rustv1 new --lantern --template parade harbor` and `rustv1 web --playground harbor -o harbor.html`.
* [Tiny Terrarium](docs/lantern-sketch.md#grow-a-tiny-terrarium) uses [grids](docs/api/grid.md) and undo to make a garden you can draw on. Start with `rustv1 new --lantern --template terrarium sprout`.
* [Art and project files](docs/lantern-assets.md) shows how to bundle graphics and sound with `embed_bytes` and load UTF-8 text with `embed_text`. Try the Star Ferry lesson or download its project ZIP.
* [Paint a melody](docs/lantern-music.md#paint-a-melody) in the playground, hear it in Moon Garden and save it as a WAV. Start a local copy with `rustv1 new --lantern --template garden song` or use [`std music`](docs/api/music.md) to transpose your own score.
* [Your first Lantern sketch](docs/lantern-sketch.md) starts with a moving star and a pixel editor. Choose a project with `rustv1 new --lantern --list` or make [Pancake Club](examples/lantern/stack.rv) with `rustv1 new --lantern --template stack cafe`.
* [Pocket Peaks](docs/lantern-sketch.md#send-a-mountain-postcard) turns numbered draws from [`std random`](docs/api/random.md) into mountain postcards. Try `rustv1 new --lantern --template peaks camp` and `rustv1 preview camp -o moon.png -- 0044` with the Lantern SDK.
* [Moon Lens](docs/lantern-sketch.md#aim-a-telescope) uses a 2D camera to pan, turn and zoom a telescope. Try `rustv1 new --lantern --template lens sky` and `rustv1 check sky` with the portable SDK. Play `sky/main.rv` in the HTML playground or use `rustv1 run sky` with the Lantern SDK.
* [Lantern for the web](docs/lantern-web.md) shows how to compile a game or drawing with `rustv1 web sky -o sky.html` and how to export HTML and PNG files from the playground.
* [LanternEngine](docs/lantern.md) covers geometry, textures, pixel art, animation, input, sound, game replays and the engine SDK. Try `rustv1 new --lantern sky`, `rustv1 run sky` and `rustv1 preview sky -o sky.png`. [Firefly Cove](examples/lantern/firefly_cove.rv) is a complete game in one file.
* [Embedding RustV](docs/embedded.md) explains synchronous callbacks, sharing types with a Rust host and building games with the engine-enabled SDK.

## Compiler and tests

RustV owns its standard API. Implementations can start in Rust and move into RustV while callers keep the same source. The CSV encoder, glob collector, RFC 3339 clock helper and Lantern library compile from RustV during the SDK build. The SDK also precompiles the matching and date libraries behind `use std regex;` and `use std time;`. [Standard API](docs/standard.md)

`make bootstrap` builds the Rust seed. `make compiler` builds stage one with RustV components for scanning, records, type and function signatures, binary expressions, [primary expressions and statement forms](compiler/syntax.rv) and [patterns](compiler/patterns.rv). `make bootstrap-report` counts the RustV compiler functions and compares regenerated code across three stages. `make check-bootstrap` also checks diagnostics and runs applications. Rust still handles scope and name resolution, nested control flow, backend code generation and the driver. [Bootstrap details](docs/toolchain.md#bootstrap)

Scanner, parser and mapped backend errors include the RustV file path, line and column. [Read a compiler error](docs/language.md#read-a-compiler-error) to see type hints, multi-file locations and how to inspect the backend output.

Run `make check` for the bootstrap comparison, language tests and runnable examples. The Linux repository tests use the bundled Git engine. Set `RUSTV_SDK` to an installed full SDK, or Make will build the full archive using Docker and extract its engines for the tests. The test harness uses Python 3. Build products go in `build/`. Use `make sdk` to package the compiler and its matched precompiled libraries. `make bench` measures native build latency and task scheduling.

The earlier Python prototype is available through `./rustv-prototype` with Python 3.11+. Its `check`, `run` and `build` commands use the prototype language subset. For example, run `./rustv-prototype check examples/tasks.rv`. The `./rustv` launcher uses the compiler built by `make compiler`.
