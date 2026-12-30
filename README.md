# <img src="docs/assets/mark.svg" width="56" height="56" align="absmiddle" alt="">&nbsp;RustV

RustV is an async-by-default language for native apps, web services and browser games. An ordinary call waits for its result. Use `spawn` to start work that the enclosing function joins on normal return.

**[Install 0.0.9](#install-rustv-with-one-command)** · **[Try the playground](https://ktheindifferent.github.io/RustV/)** · **[Find a module](docs/api/README.md)** · **[Run an example](examples/README.md)**

[The 0.0.9 release](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.9) runs on Linux, macOS and Windows on x86-64 and ARM64. This checkout is **0.1.0-dev**. [Build the development SDK](#build-and-run) to use the latest libraries in the projects below, or see [what’s changed](CHANGELOG.md).

<p align="center">
  <a href="docs/lantern.md#bank-a-pearl-through-the-reefs"><img src="docs/assets/tide-pool.png" width="30.8%" alt="Tide Pool, a game about bank shots through coral"></a>
  <a href="docs/lantern.md#edit-a-chart-in-tern-atlas"><img src="docs/assets/tern-atlas.png" width="31.8%" alt="Tern Atlas island map editor and tile palette"></a>
  <a href="docs/text-models.md#try-a-trained-model"><img src="docs/assets/flag-lab.png" width="33.4%" alt="Flag Lab displaying model predictions"></a>
</p>

## <img src="tools/ide/rustv-studio.svg" width="36" height="36" align="absmiddle" alt="">&nbsp;RustV Studio

Run `rustv ide` with the [0.1.0-dev Linux developer kit](docs/studio.md#install-the-linux-desktop-libraries) to open [Studio](docs/studio.md), an IDE written in RustV. Design a form, play a game or [test a web app](docs/studio.md#work-on-a-web-app) alongside its code.

Press **F8** in Preview to [review a run](docs/studio.md#review-a-run). Studio captures the app before you start typing and keeps the screenshot with your note. Choose which notes and screenshots to [share with an assistant](docs/studio.md#work-with-an-assistant).

## What can I build?

| Project | Start here | Explore the library |
| --- | --- | --- |
| A game with sprites and sound | [Play Reef Roll](docs/lantern.md#play-reef-roll), then [record a replay](docs/lantern.md#record-and-replay-a-game) | [Lantern](docs/api/lantern.md), [physics](docs/api/physics.md), [pathfinding](docs/api/navigation.md), [audio](docs/api/audio.md) |
| A form for desktop or web | [Design a signup app and try its validation](docs/toolchain.md#build-a-form-visually) | [Reusable designs](docs/api/forms.md#design-a-reusable-form), [scrollable forms](docs/api/ui.md#open-a-saved-form), [HTML controls](docs/api/html.md) |
| A point-and-click desktop app | [Edit a map in Tern Atlas](docs/lantern.md#edit-a-chart-in-tern-atlas) or [edit readings in Signal Desk](examples/lantern/signal_desk.rv) | [UI](docs/api/ui.md), [forms](docs/api/forms.md), [data grids](docs/api/datagrid.md) |
| A dashboard or HTTP service | [Plot a CSV](docs/web-forms.md) or [follow a live tide gauge](docs/web-forms.md#follow-a-live-tide-gauge) | [HTTP](docs/api/http.md), [event streams](docs/api/sse.md), [web apps](docs/api/webapp.md), [HTML](docs/api/html.md), [JSON](docs/api/json.md) |
| A database-backed application | [Choose a connection and bind a query](docs/databases.md) | [SQLite](docs/api/sqlite.md), [PostgreSQL](docs/api/postgres.md), [MySQL](docs/api/mysql.md), [SQL Server adapters](docs/api/mssql.md) |
| A model you can train and run locally | [Recognize drawings](docs/learning.md) or [predict the next flag](docs/text-models.md) | [Tensors](docs/api/tensor.md), [autodiff](docs/api/autodiff.md), [transformers](docs/api/transformer.md), [SafeTensors](docs/api/safetensors.md) |
| Firmware or an operating system | [Boot a freestanding program in QEMU](docs/kernels.md) | [UEFI](docs/api/uefi.md), [memory and devices](docs/api/native.md), [disk images](docs/api/disk.md) |
| A sensor node or control panel | [Check wiring](docs/boards.md#review-wiring-before-a-build), [read a Modbus station](docs/boards.md#read-a-register-station) and [log climate data](examples/iot/climate_log.rv) | [Arduino](docs/api/arduino.md), [sensors](docs/api/sensors.md), [MQTT](docs/api/mqtt.md), [Modbus](docs/api/modbus.md) |

Use [`rustv env`](docs/toolchain.md#configure-project-settings) for local settings. The [built-in MCP server](docs/toolchain.md#connect-a-local-assistant) can look up syntax, APIs and missing configuration names while keeping secret values out of its replies. [Test Lab](docs/contract-tests.md#use-test-lab) shows which functions ran, what safety checks cover them and how to replay a failure.

The [core library](core/README.md) contains RustV implementations. The [SDK directory](stdlib/README.md) connects those modules to runtimes, system libraries and the separate [LanternEngine](https://github.com/ktheindifferent/LanternEngine) and [RustV-SDL](https://github.com/ktheindifferent/RustV-SDL) projects. The migration still has native code and dependencies. RustV’s compiler and original SDK code are [GPL-3.0-only](LICENSE).

**Your application, your license.** The [RustV Runtime Exception](RUNTIME-EXCEPTION.md) in this development version lets you distribute independent applications under your own terms, including proprietary licenses. Keep the applicable notices and check the licenses of [separate components](CREDITS.md), including game engines. See [licensing your application](docs/toolchain.md#licensing-your-application).

[Contributing](CONTRIBUTING.md) · [Contributor terms](CONTRIBUTORS.md) · [Logos](docs/assets/logos/README.md) · [Credits](CREDITS.md) · [AI training opt-out](AI-TRAINING.md)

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

For a local command or service, [build the standalone SDK](docs/toolchain.md#build-a-standalone-command-sdk) with `make standalone-sdk`. It builds without Cargo and includes fourteen [built-in packages](docs/toolchain.md#use-packages-in-a-standalone-command) for directory traversal, file metadata, temporary storage, compression, machine metrics, loopback HTTP and [SQLite applications](examples/database/README.md).

For a Linux application that combines graphics, TLS, database clients and local Git access, [build the developer kit with Lantern](docs/toolchain.md#combine-lantern-and-the-linux-developer-sdk) using `make developer-lantern`. It also includes the Arduino and UEFI image compilers. Use `make developer-kit` to [install a verified local copy](docs/toolchain.md#install-a-linux-developer-kit) with an optional offline manual.

For a local desktop game, [build the standalone Lantern SDK](docs/lantern.md#build-a-standalone-game-sdk). It combines RustV-SDL, the Lantern engine and the standard command libraries. Try `build/lantern-standalone/rustv run examples/lantern/print_studio.rv` to edit a form, undo changes and export a draft.

For a complete game, run `rustv new --lantern --template pearlight --with-demo --with-tests orchard`, then `rustv play orchard --tests`. [Check the harvest](docs/lantern-web.md#check-the-harvest-in-pearlight) or watch the recorded perfect run.

For a short [practice project](docs/toolchain.md#start-a-practice-project), use the same portable SDK and offline manual. Run `rustv new --exercise fares tickets`, then `rustv test tickets`. The starter gets some fares wrong. Edit `tickets/main.rv` until all seven tests pass. See the other exercises with `rustv new --exercise --list`.

## Install RustV with one command

**One command installs the RustV compiler and portable SDK**, including Lantern core, the offline manual and playground, SQLite, loopback HTTP and host metrics. The installer selects the x86-64 or ARM64 download for your system and checks it against the release's `SHA256SUMS`.

If `rustc` or `cargo` is missing or fails its version check, the installer also puts the SDK's bundled Rust toolchain on PATH. A working Rust installation keeps its place. RustV itself always uses the matching compiler in the SDK.

**Linux, macOS or WSL** — run in a terminal.

```sh
curl -q --proto '=https' --proto-redir '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/ktheindifferent/RustV/v0.0.9/install.sh | sh
```

**Windows** — run in PowerShell.

```powershell
& ([scriptblock]::Create((Invoke-RestMethod 'https://raw.githubusercontent.com/ktheindifferent/RustV/v0.0.9/install.ps1')))
```

Open a new terminal and check `rustv --version`, `rustc --version` and `cargo --version`. Run `rustv docs` to open the offline manual.

For native Lantern windows and compiled WebAssembly, run [`rustv sdk add lantern`](docs/portable-sdk.md#add-lantern-to-a-release-kit) after installation. To include it in the original command, replace the final `| sh` with `| sh -s -- --lantern` on Unix or append ` -Lantern` on Windows. Run `rustv sdk verify lantern` to check the installation offline.

Native builds use a system linker. Install a C compiler on Linux, Command Line Tools on macOS or the Visual Studio C++ Build Tools for your architecture on Windows. The offline playground runs in a browser.

Already using the 0.0.4 or 0.0.7 portable SDK? Run `rustv update --check` to see the available version. Use `rustv update` for the base SDK or `rustv update --lantern` to include native Lantern and compiled WebAssembly. Open a new terminal and run `rustv doctor` to check the active tools. See [offline updates](docs/portable-sdk.md#manage-the-sdk) and the [migration notes](CHANGELOG.md).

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

Save the [0.0.9 portable SDK for your platform](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.9), [SHA256SUMS](https://github.com/ktheindifferent/RustV/releases/download/v0.0.9/SHA256SUMS) and the matching installer below in one folder. Keep the archive compressed and run the command from that folder.

| System | Installer | Command |
| --- | --- | --- |
| Linux, macOS or WSL | [install.sh](https://github.com/ktheindifferent/RustV/releases/download/v0.0.9/install.sh) | `sh install.sh --from .` |
| Windows PowerShell | [install.ps1](https://github.com/ktheindifferent/RustV/releases/download/v0.0.9/install.ps1) | `.\install.ps1 -From .` |

For the [optional Lantern component](docs/portable-sdk.md#add-lantern-to-a-release-kit), place the matching `rustv-…-lantern.tar.gz` in the same folder and add `--lantern` on Unix or `-Lantern` on Windows.

The Unix installer links `rustv` and `rustv1` in `~/.local/bin` and adds that directory to your shell profile when needed. Windows adds the versioned directory under `%LOCALAPPDATA%\RustV` to your user PATH. Use `--no-path` or `-NoPath` to leave PATH alone.

## Learn RustV

[Open the RustV playground and manual](https://ktheindifferent.github.io/RustV/) or [browse the printable edition](https://ktheindifferent.github.io/RustV/read/).

Start with [your first program](docs/getting-started.md) and the [design principles](docs/principles.md). Run `make docs-toolchain` and `make docs` to build the [offline guides and browser playground](docs/README.md). Open `build/site/index.html` to try the lessons. The [CLI walkthrough](docs/cli.md) uses typed arguments, byte streams and hashing. The [LanternEngine guide](docs/lantern.md) covers the optional engine build, rendering and window callbacks.

Browse the [API guides by task](docs/api.md) and look up [types and fields](docs/api-types.md). In the built manual, choose **API index** and search for `archive.create` to [write a compressed archive](docs/api/archive.md), or search for `type:archive.Writer` to find every call that uses the writer.

[Work through a station report](docs/collections.md) to try ordered sets, nested patterns, record updates and the [`seq` module](docs/standard.md#working-with-sequences). Run the examples with the 0.0.9 compiler or its matching playground.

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

Get the archives and `SHA256SUMS` from [RustV 0.0.9](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.9). Choose the SDK for the machine that will run the compiler. Extract it into a directory of its own.

- **Browser** — open `index.html` from `rustv-docs.zip` to edit and run examples offline.
- **Windows, macOS and Linux** — a [portable SDK](docs/portable-sdk.md) includes the compiler, Rust backend, Cargo, Lantern core and [precompiled data libraries](docs/portable-sdk.md#precompile-data-libraries) for Rust hosts. Use the platform's C linker.
- **Linux x86-64** — the core, playground and full SDKs include their own linker. The playground edition also bundles the offline manual. The full edition adds desktop and document tools.
- **Linux x86-64 with LanternEngine** — [the Lantern SDK](https://github.com/ktheindifferent/RustV/releases/download/v0.0.9/rustv-linux-lantern-web-sdk.tar.gz) includes a linker, live browser previews, native windows and compiled WebAssembly export. [Try Pearlight on all three](docs/lantern.md#use-the-linux-lantern-sdk).

## Install the Linux SDK

Download `rustv-linux-full-sdk.tar.gz` and `SHA256SUMS` from **Releases** under `v0.0.9`. The full x86-64 Linux SDK includes the RustV compiler, backend, linker, runtime and the native tools for desktop, document and repository operations. Application builds can run with an empty `PATH`.

```sh
sha256sum --ignore-missing --check SHA256SUMS
export RUSTV_SDK="$HOME/.local/share/rustv/0.0.9"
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

1. In VS Code 1.89 or newer, choose **Extensions → Install from VSIX** and select [RustV Language Tools 0.5.0](https://github.com/ktheindifferent/RustV/releases/download/v0.0.9/rustv-0.5.0.vsix). The [extension](.vscode/extensions/rustv) also runs from this checkout.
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

### Explore the 0.1.0 development SDK

Start a working project without downloading a template. Run
`rustv new --web harbor`, then `cd harbor` and `rustv run` to open
a live dashboard at the printed address. The [project starters](docs/toolchain.md#start-an-application-offline)
also cover desktop UI, neural networks, SQLite, Modbus, UEFI and Arduino.

These applications use the compiler and libraries on `main`. Build them from the checkout. For windowed games and graphical tools, use the [Lantern SDK](docs/lantern.md) with its window and drawing support.

| Application | Try it |
| --- | --- |
| [Tide Pool](docs/lantern.md#bank-a-pearl-through-the-reefs) | Aim a pearl at three stars, use the reef walls for bank shots and navigate moving obstacles. |
| [Night Ferry](examples/lantern/night_ferry.rv) | Click a beacon to chart a course around the islands. Press Space to visit the nearest reachable beacon. |
| [Print Studio](examples/lantern/print_studio.rv) | Edit a poster with a mouse or keyboard, change inks and save an edition locally. |
| [Petal Post](docs/lantern.md#deliver-mail-in-petal-post) | Switch loops at flowers and collect 19 letters with a bird drawn in Finch. |
| [Reef Roll](docs/lantern.md#play-reef-roll) | Search a moving reef using mouse or keyboard. Play three rounds with a sheet built in Cutline. |
| [Cutline](docs/web-forms.md#pack-sprites-in-cutline) | Cut a PNG into sprites, compare packing options and download a Lantern atlas. |
| [Tern Atlas](docs/lantern.md#edit-a-chart-in-tern-atlas) | Draw island maps with a tile palette, searchable menus, modal settings and 64 undo steps. |
| [Loop Room](examples/lantern/loop_room.rv) | Paint notes, mix six voices in [nested panes](docs/lantern.md#mix-a-loop-in-nested-panes) and save a loop. |
| [Signal Desk](examples/lantern/signal_desk.rv) | Filter and sort a [virtual table](docs/api/datagrid.md), review and undo wind corrections, pin a chart and copy a range as CSV. |
| [File receiver](docs/web-forms.md#receive-a-file) | Stream a local download into a staged file and discard it if the response is incomplete. |
| [Listening Room](docs/web-forms.md#compare-a-recording-in-listening-room) | Compare two filtered versions of a local WAV with the original, inspect the waveforms and save a take. |
| [File server](examples/web/download.rv) | Run `build/rustv1 run examples/web/download.rv -- README.md` for a local download with [resumable byte ranges](docs/api/http_stream.md#resume-a-download). |
| [Weather relay](docs/web-forms.md#watch-a-recording-arrive) | Watch a temperature chart update as data arrives, download a CSV or resume the same readings in a RustV client. |
| [Parcel](docs/web-forms.md#receive-a-delivery-in-parcel) | Receive a batch of files over loopback, check the receipt and publish the folder in one step. |
| [Waypoint and Carry](docs/web-forms.md#resume-with-waypoint-and-carry) | Pause a file transfer, restart the server and resume from its last committed byte. |
| [Fieldbook](docs/web-forms.md) | Plot sensor readings from several CSV files, validate uploads and resume an event feed in a local RustV server. |
| [Horizon Press](examples/web/horizon_press.rv) | Run `build/rustv1 run examples/web/horizon_press.rv` with the full SDK, then open the printed address to design a landscape and download its PNG. |
| [Local vector search](docs/api/tensor.md#search-local-embeddings) | [Rank places](docs/text-models.md#search-a-local-guide), filter by collection and reopen a saved index without a database service. |
| [Causal transformers](docs/api/transformer.md) | [Train a flag predictor](docs/text-models.md#try-a-trained-model), inspect probabilities in Lantern and [compare compressed checkpoints](docs/text-models.md#compare-weight-formats). |
| [Byte pair tokenizer](docs/api/tokenizer.md) | Train a vocabulary and [convert files](examples/ai/tokens.rv) to 16-bit token IDs and back. |
| [Sprite sheets](docs/api/atlas.md) | Cut artwork, pack a texture and [draw trimmed animation frames](docs/lantern.md#draw-a-trimmed-frame). |
| [Loupe Studio](docs/learning.md#edit-a-sprite-in-loupe-studio) | Paint a sprite, compare neural enlargement with repeated pixels and save a transparent PNG. |
| [Loupe](docs/learning.md#enlarge-a-sprite-with-loupe) | Double a sprite or atlas and train a tiny image model from generated masks. |
| [Image inference](docs/api/vision.md) | Prepare an image, restore a mask and compare detections with labeled targets. |
| [Image reconstruction](docs/api/tensor.md#reconstruct-an-image) | Train grouped, depthwise, dilated and transposed convolutions, average pools and subpixel layers. |
| [Recurrent layers](docs/api/autodiff.md#carry-state-across-a-stream) | Train GRU and LSTM layers on variable-length sequences or carry their states between chunks. |
| [Windpost](docs/learning.md#recognize-a-drawn-gesture) | Train a recurrent model to recognize eight pen gestures and guide a mail plane in Lantern. |
| [Ink Lab](docs/learning.md) | Train a convolutional network, save its weights and draw on an interactive pad in Lantern. |
| [Shape classifier](examples/shape_classifier.rv) | Run `build/rustv1 run examples/shape_classifier.rv -- build/marks.rvn` to train and reload a small network. |
| [Disk Browser](docs/kernels.md#browse-a-disk-over-serial) | Select GPT and [primary MBR](docs/kernels.md#select-a-primary-mbr-partition) partitions, list directories, read a byte range or check a file over serial. |
| [File Reader](docs/kernels.md#open-a-file-on-a-second-disk) | Read files from a separate disk after firmware exit. Check the whole file and display a preview with a fixed buffer. |
| [Partition map](docs/kernels.md#find-partitions-on-a-disk) | Read both GPT copies in a kernel, display the partition layout and inspect a [four-volume data disk](examples/os/volume_data.rv). |
| [Finch](docs/kernels.md#paint-a-sprite-in-finch) | Boot a mouse-driven pixel editor. Preview three frames, undo strokes and export sprites for Lantern. |
| [Trailhead](docs/kernels.md#boot-trailhead) | Boot a packing list, stopwatch and PCI browser. Edit with the keyboard, undo changes and reopen the last serial export. |
| [Split Clock](docs/kernels.md#time-laps-with-split-clock) | Record laps over serial with a live display. Export CSV and load the times as targets on the next boot. |
| [Cadence](docs/kernels.md#run-periodic-jobs) | Schedule three jobs on the ACPI PM timer after firmware exit and display completed and missed deadlines. |
| [Disk Survey](docs/kernels.md#read-a-second-disk) | Boot a read-only RustV disk sampler in QEMU. Read a separate ATA drive after firmware exit and plot nonzero byte counts and display two checksums. |
| [Serial monitor](docs/kernels.md#run-an-interactive-serial-monitor) | Boot a RustV prompt in QEMU, inspect memory and PCI devices, and browse the sample volume with `ls` and `cat`. |
| [Cabinet](examples/os/cabinet.rv) | [Browse a FAT volume](docs/kernels.md#read-a-fat-volume-after-boot) and preview files in a kernel. |
| [Partition table](docs/kernels.md#describe-a-partition-table) | Generate RustV code for nested records and write a data disk with two primary partitions. |
| [Temperature display](examples/os/scope.rv) | [Share a packed record](docs/kernels.md#share-a-binary-record) between a hosted program and a kernel, then boot a chart of the readings. |
| [System inventory](examples/os/inventory.rv) | Display PCI addresses, interrupt capacities and memory totals with a [freestanding console](docs/kernels.md#print-a-boot-log). |
| [Boot log](examples/os/logbook.rv) | [Run cooperative jobs](docs/kernels.md#run-cooperative-jobs) and route UTF-8 messages through a bounded mailbox. |
| [UEFI boot report](examples/os/boot_card.rv) | Run `make compiler-os` and `build/rustv-os examples/os/boot_card.rv -o build/BOOTX64.EFI`. The [kernel guide](docs/kernels.md) covers QEMU, memory maps and the framebuffer. |
| [Kernel fault banner](examples/os/fault_banner.rv) | Add [a stack-guard diagnostic](docs/kernels.md#stop-on-a-kernel-fault) to a paged kernel with `--fault-handler`. |
| [Two-channel sampler](examples/arduino/trace.rv) | [Record timed ADC pairs](docs/boards.md#capture-two-channels), change the interval over serial and replay a checked waveform on an emulator. |
| [Panel Meter](examples/iot/panel_meter.rv) | [Simulate three concurrent reads](docs/boards.md#follow-the-station-on-a-desktop) on loopback, or decode a recorded serial reply. |
| [Register station](examples/arduino/register_bank.rv) | [Read two analog channels](docs/boards.md#read-a-register-station) over Modbus RTU or [simulate a register bank](docs/api/modbus.md) in the playground. |
| [Arduino rolling meter](examples/arduino/meter.rv) | [Keep an eight-sample window](docs/boards.md#run-the-rolling-meter) between calls and stream CSV. |
| [Arduino light probe](examples/arduino/light_probe.rv) | Run `make compiler-arduino` and `build/rustv-arduino uno examples/arduino/light_probe.rv build/probe.hex` to produce Intel HEX. The [board guide](docs/boards.md) also shows how to send emulated readings to MQTT. |
| [Trace Scope](examples/lantern/trace_scope.rv) | [Read a board capture](docs/boards.md#inspect-a-recording), zoom in on rising edges and export the visible samples as CSV. |
| [Climate logger](examples/iot/climate_log.rv) | Convert SHT3x or SHT4x serial captures into temperature and humidity CSV files for [Fieldbook](examples/web/fieldbook.rv). See the [sensor guide](docs/api/sensors.md). |
| [Sensor node](examples/iot/sensor_node.rv) | With an MQTT 3.1.1 broker on a local test port, run `build/rustv1 run examples/iot/sensor_node.rv -- 1883`. The program filters simulated samples, checks serial frames and verifies all three MQTT delivery levels. |

Compare the [sensor output](docs/language.md#fixed-size-arrays) with your results. The [command-line recipes](docs/ports.md) show how to combine programs in a pipeline.

To try the [HTTP server](examples/server.rv), run `rustv run examples/server.rv` with the portable SDK or `build/rustv1 run examples/server.rv` after `make compiler`. It prints a loopback URL with an available port. In another terminal, run `curl` followed by that URL. Expect `Hello from RustV!` and the server to exit after one request. See [loopback HTTP](docs/local-http.md) for the portable package and [Serve a local route](docs/api/http.md#serve-a-local-route) for the full SDK.

## Language and core library

* [Data processing](docs/data.md) covers CSV dialects, streaming, random access, statistics and usage strings.
* [Command-line tools](docs/cli.md) explains typed arguments, streaming byte I/O and BLAKE3 in the portable SDK.
* [Color and palettes](docs/color.md) covers conversion, contrast, terminal swatches and LanternEngine gradients.
* [Identifiers](docs/identifiers.md) covers UUIDs, ULIDs, MongoDB ObjectIds, CUIDs and NanoIDs.
* [QR codes and images](docs/qr.md) demonstrates rendering, scanning and bitmap conversion.
* [Standard API](docs/standard.md) covers async tasks, channels, JSON, CSV, HTTP, URLs, XML, filesystem globs, logging, error chains, encoding, audio, [digital filters](docs/api/dsp.md), [signal plots](docs/api/plot.md) and [pen strokes](docs/api/strokes.md).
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

See [Expansion suggestions](EXPANSION-SUGGESTIONS.md) for open projects and a first test for each idea.

To follow a standard import, start in [the RustV library](core/README.md) and check [the native adapters](stdlib/README.md). See [the test suites](tests/README.md) for examples and [the Make recipes](mk/README.md) for build targets. [Repository layout](PROJECT-CONTEXT/structure.md) explains how to move or add files.

RustV owns its standard API. Implementations can start in Rust and move into RustV while callers keep the same source. The CSV encoder, glob collector, RFC 3339 clock helper and Lantern library compile from RustV during the SDK build. The SDK also precompiles the matching and date libraries behind `use std regex;` and `use std time;`. [Standard API](docs/standard.md)

`make bootstrap` builds the Rust seed. `make compiler` builds stage one with RustV components for scanning, records, type and function signatures, binary expressions, [primary expressions and statement forms](compiler/syntax.rv) and [patterns](compiler/patterns.rv). `make bootstrap-report` counts the RustV compiler functions and compares regenerated code across three stages. `make check-bootstrap` also checks diagnostics and runs applications. Rust still handles scope and name resolution, nested control flow, backend code generation and the driver. [Bootstrap details](docs/toolchain.md#bootstrap)

Scanner, parser and mapped backend errors include the RustV file path, line and column. [Read a compiler error](docs/language.md#read-a-compiler-error) to see type hints, multi-file locations and how to inspect the backend output.

Run `make check` for the bootstrap comparison, language tests and runnable examples. The Linux repository tests use the bundled Git engine. Set `RUSTV_SDK` to an installed full SDK, or Make will build the full archive using Docker and extract its engines for the tests. The test harness uses Python 3. Build products go in `build/`. Use `make sdk` to package the compiler and its matched precompiled libraries. `make bench` measures native build latency and task scheduling.

The earlier Python prototype is available through `./rustv-prototype` with Python 3.11+. Its `check`, `run` and `build` commands use the prototype language subset. For example, run `./rustv-prototype check examples/tasks.rv`. The `./rustv` launcher uses the compiler built by `make compiler`.
