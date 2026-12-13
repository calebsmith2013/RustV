# RustV

RustV is an experimental async-first programming language with a first-party core library. Its native compiler builds native executables from one or more `.rv` files. Every function can suspend. A plain call waits for its result, and `spawn` starts a child task that the enclosing function joins on normal return.

This branch develops compiler and SDK version `0.0.2-dev`. The latest tagged release is `0.0.1`. Run `rustv1 --version` to identify an installed compiler. RustV's original compiler and SDK code are licensed under GPL-3.0-only. The Gitbox port retains its upstream license, and bundled third-party components retain their respective licenses. [License](LICENSE)

## Install the Linux SDK

Download `rustv-linux-full-sdk.tar.gz` and `SHA256SUMS` from the 0.0.1 release. The full x86-64 Linux SDK includes the RustV compiler, backend, linker, runtime and Gitbox engines. Application builds can run with an empty `PATH`. [Release downloads](https://github.com/ktheindifferent/RustV/releases/tag/v0.0.1)

```sh
sha256sum --ignore-missing --check SHA256SUMS
export RUSTV_SDK="$HOME/.local/share/rustv/0.0.1"
mkdir -p "$RUSTV_SDK"
tar -xzf rustv-linux-full-sdk.tar.gz -C "$RUSTV_SDK"
"$RUSTV_SDK/rustv1" --version
"$RUSTV_SDK/rustv1" build "$RUSTV_SDK"/ports/gitbox/*.rv -o gitbox
./gitbox --help
```

Keep the SDK at its installation path while using the resulting executable. Multiple applications can share one installation. The smaller `rustv-linux-sdk.tar.gz` contains the compiler and precompiled standard library. Document conversion, desktop and bundled Git operations use the full SDK.

The [Gitbox port on this branch](docs/gitbox.md) uses APIs introduced after 0.0.1. For these sources, build the development SDK with `make sdk-linux-full` and extract it into a separate directory. [Build prerequisites](docs/toolchain.md#multi-file-applications-and-the-linux-sdk)

## Syntax highlighting in Visual Studio Code

1. In VS Code 1.89 or newer, choose **File → Open Folder…** and open the cloned RustV folder. Trust the workspace if prompted.
2. Click **Install** when VS Code recommends **RustV Syntax**. If you dismissed the prompt, open **Extensions** in the sidebar, search for `@recommended`, and click **Install Workspace Extension** beside **RustV Syntax**.
3. Open [examples/word_count.rv](examples/word_count.rv). The language indicator at the bottom right should read **RustV**, and your theme should color the keywords, types, strings, and comments.

The extension lives in the clone and needs no build step. To add or adjust a syntax rule, edit the [TextMate grammar](.vscode/extensions/rustv/syntaxes/rustv.tmLanguage.json), then run **Developer: Reload Window** from the Command Palette to see the change. [VS Code workspace extension guide](https://code.visualstudio.com/updates/v1_89#_local-workspace-extensions)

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

The example uses a typed map, matches on missing values, and writes rows in key order. The first SDK build downloads pinned Rust dependencies. Once installed, the compiler builds standard-only applications offline by linking the precompiled host libraries.

`rustv1 build main.rs -o app` also accepts a subset of Rust, including `Option`, `Result`, native paths, byte slices, named structs and enums with payloads. For an incremental port, `rustv-import --function NAME file.rs` emits editable RustV with the selected function and its data types. Gitbox uses imported functions for provider defaults, document classification, training-text and Git LFS detection, and export manifest paths. [Supported Rust, examples and differential tests](docs/rust-import.md)

To require precompiled dependencies, use `rustv1 build --sdk-only main.rv -o app`.
The compiler reports the location of any import that would switch the build to
Cargo. [SDK-only builds](docs/toolchain.md#requiring-precompiled-dependencies)

## Build Gitbox with the Linux SDK

`make sdk-linux-full` packages the Rust backend, linker, native libraries, Gitbox sources, Git LFS, desktop and document engines together. After extracting the archive, this command builds the port offline on x86-64 Linux with no host Cargo, Rust compiler or linker:

```sh
"$sdk/rustv1" build "$sdk"/ports/gitbox/*.rv -o gitbox
./gitbox --help
```

Set `sdk` to the absolute installation directory. Repeating this build with the same inputs lets the bundled driver verify the existing executable and skip compilation and linking. Applications share the installed runtime libraries. [Linux SDK build behavior](docs/toolchain.md#multi-file-applications-and-the-linux-sdk)

Run `gitbox --help` for the pinned upstream command reference and `gitbox help` for RustV-specific commands and differences. The port supports repository discovery and sync, archive and Parquet export, research filtering, verified shard storage, a private desktop display, scheduled syncs and an encrypted credential store. On a repeat external sync, Gitbox can check up to eight missing checkouts' remote HEADs concurrently and reuse verified exports. The SDK precompiles the research classifier, binary summaries and checkout discovery from RustV. The CLI verifies filtered receipts and batches row removals from shared shards. Gitbox’s 41 MCP tools use a RustV implementation of incremental indexing, code and document retrieval, graph traversal, context assembly and project memory. The Gitbox guide identifies the upstream revision and current coverage. [Gitbox build instructions and compatibility](docs/gitbox.md)

## Try another example

| Source | What it demonstrates | Run after compiling |
| --- | --- | --- |
| [Word count](examples/word_count.rv) | Unicode whitespace, maps, optional values, CSV | `build/word_count "pear apple pear"` |
| [Tasks](examples/tasks.rv) | Start a child while the parent continues | `build/tasks` |
| [Space budget](examples/space_budget.rv) | Linux space queries, error propagation, exit codes | `build/space_budget . 1000` |
| [Music catalog](examples/music_catalog.rv) | Decode a JSON record, resolve a media URL and emit CSV | `build/music_catalog` |
| [External URL crate](examples/rust_url/main.rv) | Call Rust directly with Cargo dependencies | `make check-interop` |
| [WAV inventory](examples/wav_inventory.rv) | Report audio metadata for matching files | `build/wav_inventory "*.wav"` |
| [Movement](examples/movement.rv) | Advance an actor by half a second using Lantern vectors and record field assignment | `build/movement` |
| [Geometry](ports/geometry.rv) | Lantern vectors and a MrWane distance calculation | `build/geometry` |

Use the same build command for each example, replacing the source and output paths. The geometry example runs without game assets. The texture and model examples under `ports/` use assets from a local MrWane checkout as their working directory.

## Language and core library

* [Standard API](docs/standard.md) covers async tasks, channels, JSON, CSV, HTTP, URLs, XML, filesystem globs, logging, error chains, encoding and audio.
* [Gitbox port](docs/gitbox.md) covers forge discovery, checkout synchronization, archive and Parquet interoperability, bundled converters and differential tests.
* [Native toolchain and Rust imports](docs/toolchain.md) covers SDK packaging, Cargo interoperability, bootstrap stages and benchmarks.
* [Language guide](docs/language.md) covers control flow, typed collections and optional values.
* [System utilities](docs/system.md) covers recoverable errors, CLI arguments, filesystem statistics, and the dysk capability study.
* [Lantern module](docs/lantern.md) covers the native geometry, texture and GLB APIs.

## Compiler and tests

RustV owns its standard API. Implementations can start in Rust and move into RustV while callers keep the same source. The CSV encoder, glob collector, RFC 3339 clock helper and Lantern library compile from RustV during the SDK build. The SDK also precompiles the matching and date libraries behind `use std regex;` and `use std time;`. [Standard API](docs/standard.md)

`make bootstrap` builds the Rust seed. `make compiler` builds stage one with a RustV scanner, record parser and renderer, binary-expression parser, and type parser. `make check-bootstrap` rebuilds the next compiler, checks regenerated code, and runs an application with it. Primary expressions, statements, scope checks and the backend driver still use Rust. Whole-compiler self-hosting, Rust-style ownership checking, and full LanternEngine and MrWane execution remain in development.

Scanner and parser errors include the RustV file path, line, and column. Type errors reported by `rustc` currently refer to the generated Rust.

Run `make check` for the bootstrap comparison, language tests and runnable examples. The Linux Gitbox MCP tests use the bundled Git engine. Set `RUSTV_SDK` to an installed full SDK, or Make will build the full archive using Docker and extract its engines for the tests. The test harness uses Python 3. Build products go in `build/`. Use `make sdk` to package the compiler and its matched precompiled libraries. `make bench` measures native build latency and task scheduling.

The earlier Python prototype is available through `./rustv` with Python 3.11+. Its `check`, `run`, and `build` commands use the prototype language subset. [The HTTP server](examples/server.rv) runs with `./rustv run examples/server.rv` and listens on loopback port 8080.
