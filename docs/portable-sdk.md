# Portable SDK

Use this profile to build command-line programs with precompiled standard
modules. Each directory contains a host compiler, source importer and
libraries for **one target**. The driver invokes the host's matching Rust
toolchain and target linker. It never creates a Cargo project for an app.

## Prepare the host SDK

Install Python 3.11 or newer, rustc and Cargo from one toolchain and the
host C compiler, archiver and linker. On macOS use the Command Line Tools.
From the RustV source directory, choose a new directory for each SDK.

```sh
python3 tools/build_portable_sdk.py --output build/host
python3 tests/portable_sdk.py build/host
build/host/rustv1 build examples/word_count.rv -o build/word_count
build/word_count "pear apple pear"
```

The builder runs both compiler stages, compiles the locked library graph
and importer with Cargo, collects target libraries and host proc macros,
and links a sample without running it. The directory appears only after
the link succeeds. The builder refuses to overwrite an existing SDK.
By default it writes to `build/portable/TARGET`. Move the directory as a
unit. Rebuild it after changing Rust versions. Inspect `sdk.version` for
the toolchain, host, target and hashes of the top-level libraries and
selected packages.

To include a precompiled package, repeat `--package NAME` for each
selection. The builder accepts only workspace packages under
`stdlib/packages` marked `portable = true` in `[package.metadata.rustv]`.
The package and library must share the same Rust identifier. Cargo resolves
the selected packages with the standard modules so that exported types
use the same dependency versions. Applications import them with
`use sdk NAME;`. No package is selected by default.

## Use another target

Install the target's Rust standard library and C toolchain first. For
example, on an Intel Mac with the macOS SDK and MinGW-w64 installed, use
these commands after adding the corresponding targets with rustup.

```sh
python3 tools/build_portable_sdk.py --target aarch64-apple-darwin
python3 tools/build_portable_sdk.py --target x86_64-pc-windows-gnu
build/portable/x86_64-pc-windows-gnu/rustv1 build examples/word_count.rv -o build/words.exe
```

When the default linker is unsuitable, set the Cargo target variable
such as `CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER` to its executable
path for SDK preparation and application compilation. The driver reads
that variable directly. C build scripts may also need `CC_aarch64_unknown_linux_gnu`
and `AR_aarch64_unknown_linux_gnu` while preparing the SDK.

On Unix hosts, `--zig` provides another way to target GNU/Linux x86-64 or
ARM64 without a separately installed GNU sysroot. Install Zig on PATH or
set `ZIG` to its executable for both steps. The wrappers translate the
Rust target triple for Zig and use its archiver. An explicit linker
variable takes priority. The sample link prepares Zig's runtime cache.
Preserve that cache between invocations.

```sh
python3 tools/build_portable_sdk.py --zig --target x86_64-unknown-linux-gnu
python3 tools/build_portable_sdk.py --zig --target aarch64-unknown-linux-gnu
python3 tests/portable_sdk.py build/portable/*
```

The test command runs both drivers, links examples, checks unsupported
imports and executes examples only for the host target. Cross-linking
does not exercise the foreign operating system.

## Module coverage

The profile contains `bytes`, `csv`, `encoding`, `env`, `error`, `fs`, `glob`,
`io`, `json`, `log`, `math`, `random`, `regex`, `task`, `text`, `time`, `toml`,
`url`, `wav` and `xml`. Existing platform limits on individual operations
still apply. Compressed JSON snapshots and `encoding.open_aes256_gcm`
require the full profile.

Use the [full toolchain](toolchain.md) for Lantern, Cargo imports,
Gitbox storage, archive, playback, desktop, document, Git, HTTP,
LFS, Parquet, process, service, syntax and vault APIs. The portable
profile omits the bundled compiler backend and shared runtime image.
It leaves the default workspace features and Linux packaging intact.
